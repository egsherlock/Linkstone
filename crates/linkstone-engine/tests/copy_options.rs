//! Copy options by setting group (`docs/COPY-OPTIONS.md`), the guard against copying a
//! main that looks reset (`docs/IMPROVEMENTS.md` 1.3), and what an account had before it
//! was linked (`before_linking`), with bring back and unlinking for some accounts only.

mod common;

use common::*;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::{Fs, Native};
use linkstone_engine::records::{COPY_SAME, copy_history};
use linkstone_engine::settings::{SETTINGS_FILE, group_digest};
use linkstone_engine::{
    Action, Answers, CopyFile, HeldBack, Note, Question, Request, RequestKind, SettingGroups,
    SettingsGroup, SettingsRefusal, before_linking, history,
};

fn journal_contents(fx: &Fx) -> linkstone_core::journal::Contents {
    linkstone_core::journal::read(
        &Native::default(),
        &fx.v.linkstone_dir().join("journal.jsonl"),
    )
    .unwrap()
}

fn no_files() -> ShareSet {
    ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

fn camera() -> SettingGroups {
    SettingGroups {
        camera: true,
        ..SettingGroups::default()
    }
}

fn read(fx: &Fx, account: &str, file: &str) -> Vec<u8> {
    std::fs::read(fx.v.account(account).path().join(file)).unwrap()
}

fn take_away(fx: &Fx, path: &std::path::Path) {
    let g = fx.install.guard();
    let to = fx.install.elsewhere().join(format!(
        "{}-{}",
        path.parent()
            .and_then(|p| p.file_name())
            .unwrap()
            .to_string_lossy(),
        path.file_name().unwrap().to_string_lossy()
    ));
    Native::default()
        .move_exclusive(&g.check(path), &g.check(&to))
        .unwrap();
}

const MAIN_SETTINGS: &[u8] = b"SET cameraDistanceMaxZoomFactor \"2.6\"\r\nSET seenRegionalChatDisabled \"1\"\r\nSET chatStyle \"im\"\r\n";
const OWN_SETTINGS: &[u8] =
    b"SET cameraSmoothStyle \"1\"\r\nSET flaggedTutorials \"x\"\r\nSET chatStyle \"classic\"\r\n";

fn two_accounts() -> Fx {
    Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(SETTINGS_FILE, MAIN_SETTINGS);
        let a = v.add_account("100#2");
        a.write(SETTINGS_FILE, OWN_SETTINGS);
        names(&["100#1", "100#2"])
    })
}

#[test]
fn link_merges_only_the_chosen_group_and_keeps_every_other_line() {
    let fx = two_accounts();
    let req = Request::new(RequestKind::Link)
        .with_share(no_files())
        .with_settings(camera());
    let p = fx.plan(&req);
    let ap = p.accounts.iter().find(|a| a.account == fx.acct(1)).unwrap();
    assert_eq!(ap.loses_settings, vec![SettingsGroup::Camera]);
    let c = &ap.settings[0];
    assert_eq!(c.group, SettingsGroup::Camera);
    assert_eq!(
        c.changes.added,
        vec!["cameraDistanceMaxZoomFactor".to_string()]
    );
    assert_eq!(c.changes.removed, vec!["cameraSmoothStyle".to_string()]);
    assert!(c.changes.changed.is_empty());
    assert!(ap.actions.iter().any(|a| matches!(
        a,
        Action::CopySettings { groups } if groups == &vec![SettingsGroup::Camera]
    )));
    let r = fx.exec(&p);
    assert!(r.done.contains(&fx.acct(1)), "{r:?}");
    assert_eq!(
        read(&fx, "100#2", SETTINGS_FILE),
        b"SET flaggedTutorials \"x\"\r\nSET chatStyle \"classic\"\r\nSET cameraDistanceMaxZoomFactor \"2.6\"\r\n"
            .to_vec(),
        "chat style and the flag stay the account's own"
    );
    // The journal records the group by the main's values only.
    let facts = copy_history(&journal_contents(&fx));
    let f = facts.iter().find(|f| f.thing == "camera").unwrap();
    assert_eq!(f.file, SETTINGS_FILE);
    assert_eq!(
        f.source_sha.as_deref(),
        Some(group_digest(Some(MAIN_SETTINGS), SettingsGroup::Camera).as_str())
    );
    assert!(!f.same && f.written_sha.is_some());
}

#[test]
fn game_settings_and_chat_windows_switches_do_nothing() {
    let fx = two_accounts();
    fx.v.account("100#1")
        .write("chat-frontend-cache.txt", b"main chat\n");
    let before = read(&fx, "100#2", SETTINGS_FILE);
    let share = ShareSet {
        game_settings: true,
        chat_windows: true,
        ..no_files()
    };
    let p = fx.plan(&Request::new(RequestKind::Link).with_share(share));
    let ap = p.accounts.iter().find(|a| a.account == fx.acct(1)).unwrap();
    assert!(
        !ap.actions
            .iter()
            .any(|a| matches!(a, Action::CopyFile { .. } | Action::CopySettings { .. })),
        "{:?}",
        ap.actions
    );
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", SETTINGS_FILE), before);
    assert!(
        !fx.v
            .account("100#2")
            .path()
            .join("chat-frontend-cache.txt")
            .exists()
    );
}

#[test]
fn values_already_equal_write_nothing_and_are_confirmed_once() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(SETTINGS_FILE, MAIN_SETTINGS);
        let a = v.shared_account("100#2", &m);
        // Same camera value, other lines differ, LF endings.
        a.write(
            SETTINGS_FILE,
            b"SET flaggedTutorials \"y\"\nSET CAMERADISTANCEMAXZOOMFACTOR \"2.6\"\n",
        );
        names(&["100#1", "100#2"])
    });
    let before = read(&fx, "100#2", SETTINGS_FILE);
    let req = Request::new(RequestKind::Update)
        .with_share(no_files())
        .with_settings(camera());
    let p = fx.plan(&req);
    assert!(!p.changes_anything(), "{p:?}");
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", SETTINGS_FILE), before);
    let facts = copy_history(&journal_contents(&fx));
    assert_eq!(facts.len(), 1, "{facts:?}");
    assert!(facts[0].same && facts[0].thing == "camera");
    let text = std::fs::read_to_string(fx.v.linkstone_dir().join("journal.jsonl")).unwrap();
    assert_eq!(
        text.matches(&format!("\"step\":\"{COPY_SAME}\",\"phase\":\"done\""))
            .count(),
        1
    );
    fx.run(&req);
    assert_eq!(copy_history(&journal_contents(&fx)).len(), 1);
}

#[test]
fn bring_back_after_a_merge_restores_the_exact_original_bytes() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(SETTINGS_FILE, MAIN_SETTINGS);
        let a = v.shared_account("100#2", &m);
        // Mixed endings, no newline at the end, a value that is not UTF-8.
        a.write(
            SETTINGS_FILE,
            b"SET cameraSmoothStyle \"\xff\"\nSET other \"1\"\r\nSET cameraYawA \"3\"",
        );
        names(&["100#1", "100#2"])
    });
    let original = read(&fx, "100#2", SETTINGS_FILE);
    let up = fx.run(
        &Request::new(RequestKind::Update)
            .with_share(no_files())
            .with_settings(camera()),
    );
    assert!(up.done.contains(&fx.acct(1)), "{up:?}");
    assert_ne!(read(&fx, "100#2", SETTINGS_FILE), original);
    let r = fx.run(&Request::new(RequestKind::BringBack { from: up.op }));
    assert!(r.done.contains(&fx.acct(1)), "{r:?}");
    assert_eq!(read(&fx, "100#2", SETTINGS_FILE), original);
}

#[test]
fn a_settings_file_over_the_cap_is_refused_and_left_alone() {
    let fx = two_accounts();
    let mut big = b"SET cameraSmoothStyle \"1\"\r\n".to_vec();
    big.resize(4 * 1024 * 1024 + 1, b'#');
    fx.v.account("100#2").write(SETTINGS_FILE, &big);
    let p = fx.plan(
        &Request::new(RequestKind::Link)
            .with_share(no_files())
            .with_settings(camera()),
    );
    let ap = p.accounts.iter().find(|a| a.account == fx.acct(1)).unwrap();
    assert!(ap.notes.contains(&Note::SettingsFileRefused {
        on_main: false,
        reason: SettingsRefusal::TooLarge
    }));
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", SETTINGS_FILE), big);
}

// ---------------------------------------------------------------------------------------
// Part 2: a main that looks reset

fn binds(n: usize) -> Vec<u8> {
    let mut out = b"BINDINGMODE 0\r\n".to_vec();
    for i in 0..n {
        out.extend(format!("bind K{i} ACTION{i}\r\n").into_bytes());
    }
    out
}

fn macros(n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..n {
        out.extend(
            format!("MACRO {i} \"M{i}\" INV_Misc_QuestionMark\r\n/say {i}\r\nEND\r\n").into_bytes(),
        );
    }
    out
}

fn linked_with_binds() -> Fx {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", &binds(30));
        m.write("macros-cache.txt", &macros(4));
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    fx.run(&Request::new(RequestKind::Link));
    fx
}

#[test]
fn a_main_whose_keybinds_look_reset_is_not_copied_and_the_rest_proceeds() {
    let fx = linked_with_binds();
    let m = fx.v.account("100#1");
    m.write("bindings-cache.wtf", &binds(2));
    m.write("macros-cache.txt", &macros(5));
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(
        p.questions.contains(&Question::MainLooksReset {
            thing: CopyFile::Keybinds,
            before: 30,
            now: 2
        }),
        "{:?}",
        p.questions
    );
    assert_eq!(p.questions.len(), 1, "asked once per run");
    assert!(p.can_apply(), "never blocks the rest");
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 2, "{r:?}");
    for a in ["100#2", "100#3"] {
        assert_eq!(read(&fx, a, "bindings-cache.wtf"), binds(30), "{a}");
        assert_eq!(read(&fx, a, "macros-cache.txt"), macros(5), "{a}");
    }
    // Answered: copied.
    let p = fx.plan(&Request::new(RequestKind::Update).with_answers(Answers {
        copy_reset_main: vec![CopyFile::Keybinds],
        ..Answers::default()
    }));
    assert!(p.questions.is_empty(), "{:?}", p.questions);
    fx.exec(&p);
    for a in ["100#2", "100#3"] {
        assert_eq!(read(&fx, a, "bindings-cache.wtf"), binds(2), "{a}");
    }
}

#[test]
fn a_missing_or_empty_main_file_looks_reset_and_small_files_never_do() {
    let fx = linked_with_binds();
    take_away(
        &fx,
        &fx.v.account("100#1").path().join("bindings-cache.wtf"),
    );
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.contains(&Question::MainLooksReset {
        thing: CopyFile::Keybinds,
        before: 30,
        now: 0
    }));
    fx.v.account("100#1").write("bindings-cache.wtf", b"");
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.contains(&Question::MainLooksReset {
        thing: CopyFile::Keybinds,
        before: 30,
        now: 0
    }));
    // Half or more is not "most".
    fx.v.account("100#1")
        .write("bindings-cache.wtf", &binds(15));
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.is_empty(), "{:?}", p.questions);
    // Below the floor never trips: 4 macros (floor 3) to 1 does, 2 to 0 does not.
    fx.v.account("100#1").write("macros-cache.txt", &macros(1));
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.contains(&Question::MainLooksReset {
        thing: CopyFile::Macros,
        before: 4,
        now: 1
    }));
    let small = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("macros-cache.txt", &macros(2));
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    small.run(&Request::new(RequestKind::Link));
    // Above zero, below the floor never trips: 2 macros to 1.
    small
        .v
        .account("100#1")
        .write("macros-cache.txt", &macros(1));
    let p = small.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.is_empty(), "{:?}", p.questions);
    // An empty main file is never copied: nothing to lose, no question.
    small.v.account("100#1").write("macros-cache.txt", b"");
    let p = small.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.is_empty(), "{:?}", p.questions);
    // L4-1: a main file holding no macros at all asks whatever the floor: 2 to none.
    small.v.account("100#1").write(
        "macros-cache.txt",
        b"
",
    );
    let p = small.plan(&Request::new(RequestKind::Update));
    assert!(
        p.questions.contains(&Question::MainLooksReset {
            thing: CopyFile::Macros,
            before: 2,
            now: 0
        }),
        "{:?}",
        p.questions
    );
}

#[test]
fn a_settings_group_whose_every_name_vanished_is_held_back() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(
            SETTINGS_FILE,
            b"SET cameraSmoothStyle \"4\"\r\nSET cameraYawA \"2\"\r\nSET chatStyle \"im\"\r\n",
        );
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let groups = SettingGroups {
        camera: true,
        chat_options: true,
        ..SettingGroups::default()
    };
    fx.run(
        &Request::new(RequestKind::Link)
            .with_share(no_files())
            .with_settings(groups),
    );
    // A reset main: no camera settings left, chat style changed.
    fx.v.account("100#1")
        .write(SETTINGS_FILE, b"SET chatStyle \"classic\"\r\n");
    let req = Request::new(RequestKind::Update)
        .with_share(no_files())
        .with_settings(groups);
    let p = fx.plan(&req);
    assert!(
        p.questions.contains(&Question::SettingsLookReset {
            group: SettingsGroup::Camera,
            before: 2,
            now: 0
        }),
        "{:?}",
        p.questions
    );
    fx.exec(&p);
    let got = read(&fx, "100#2", SETTINGS_FILE);
    let text = String::from_utf8_lossy(&got);
    assert!(text.contains("SET cameraSmoothStyle \"4\""), "{text}");
    assert!(text.contains("SET chatStyle \"classic\""), "{text}");
    let p = fx.plan(&req.clone().with_answers(Answers {
        copy_reset_settings: vec![SettingsGroup::Camera],
        ..Answers::default()
    }));
    assert!(p.questions.is_empty());
    fx.exec(&p);
    let got = read(&fx, "100#2", SETTINGS_FILE);
    assert!(!String::from_utf8_lossy(&got).contains("camera"));
}

// ---------------------------------------------------------------------------------------
// Part 3: what an account had before it was linked; bring back and unlink for some

fn three_linked() -> (Fx, linkstone_core::model::OpId) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        v.shared_account("100#4", &m);
        names(&["100#1", "100#2", "100#3", "100#4"])
    });
    let r = fx.run(&Request::new(RequestKind::Link));
    (fx, r.op)
}

#[test]
fn before_linking_names_the_link_and_bring_back_for_one_account_is_accepted() {
    let (fx, op) = three_linked();
    let list = before_linking(&fx.platform, &fx.input).unwrap();
    let accounts: Vec<_> = list.iter().map(|b| b.account.clone()).collect();
    // Not the main, not the adopted account.
    assert_eq!(accounts, vec![fx.acct(1), fx.acct(2)]);
    for b in &list {
        assert_eq!(b.op, op);
        assert!(!b.when.is_empty());
        let p = fx.plan(
            &Request::new(RequestKind::BringBack { from: b.op }).with_accounts([b.account.clone()]),
        );
        assert!(p.can_apply(), "{:?} {:?}", p.blockers, p.questions);
    }
    // Bring back account 2 only.
    let r = fx.run(&Request::new(RequestKind::BringBack { from: op }).with_accounts([fx.acct(1)]));
    assert_eq!(r.done, vec![fx.acct(1)], "{r:?}");
    assert!(fx.is_real(1));
    assert!(fx.linked_to(2, 0) && fx.linked_to(3, 0));
    let list = before_linking(&fx.platform, &fx.input).unwrap();
    assert_eq!(
        list.iter().map(|b| b.account.clone()).collect::<Vec<_>>(),
        vec![fx.acct(2)]
    );
    // Linked again: the new link's restore point holds its own settings now.
    let again = fx.run(&Request::new(RequestKind::Link).with_accounts([fx.acct(1)]));
    let list = before_linking(&fx.platform, &fx.input).unwrap();
    let b = list.iter().find(|b| b.account == fx.acct(1)).unwrap();
    assert_eq!(b.op, again.op);
}

#[test]
fn before_linking_leaves_out_what_bring_back_would_refuse() {
    // A damaged restore point.
    let (fx, _) = three_linked();
    let rps = fx.v.linkstone_dir().join("restore-points");
    let mut stack = vec![rps];
    let mut victim = None;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let t = e.file_type().unwrap();
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file()
                && e.path().to_string_lossy().contains("100#2")
                && e.path().extension().is_some_and(|x| x == "lua")
            {
                victim = Some(e.path());
            }
        }
    }
    take_away(&fx, &victim.expect("a saved addon file of 100#2"));
    let list = before_linking(&fx.platform, &fx.input).unwrap();
    assert!(!list.iter().any(|b| b.account == fx.acct(1)), "{list:?}");
    assert!(list.iter().any(|b| b.account == fx.acct(2)), "{list:?}");

    // The main changed since.
    let (fx, _) = three_linked();
    fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    let mut input = fx.input.clone();
    input.main = Some(fx.acct(1));
    let list = before_linking(&fx.platform, &input).unwrap();
    assert!(list.is_empty(), "{list:?}");
}

#[test]
fn unlinking_some_accounts_leaves_the_others_and_history_names_only_them() {
    let (fx, _) = three_linked();
    let r = fx.run(&Request::new(RequestKind::UnlinkAll).with_accounts([fx.acct(2)]));
    assert_eq!(r.done, vec![fx.acct(2)], "{r:?}");
    assert!(fx.is_real(2));
    assert!(fx.linked_to(1, 0) && fx.linked_to(3, 0));
    let h = history(&fx.platform, &fx.input).unwrap();
    let e = h.entries.iter().find(|e| e.op == r.op).unwrap();
    assert_eq!(e.accounts, vec![fx.acct(2)]);
}

// ---------------------------------------------------------------------------------------
// N3-1: the reset guard on a first copy (no earlier copy of the thing to the account)

/// A main and accounts with `binds` keybind lines each (`None`: no keybinds file).
fn first_copy(main: Option<usize>, accounts: &[Option<usize>]) -> Fx {
    let mut list = vec!["100#1".to_string()];
    list.extend((0..accounts.len()).map(|i| format!("100#{}", i + 2)));
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        if let Some(n) = main {
            m.write("bindings-cache.wtf", &binds(n));
        }
        for (i, b) in accounts.iter().enumerate() {
            let a = v.add_account(format!("100#{}", i + 2));
            if let Some(n) = b {
                a.write("bindings-cache.wtf", &binds(*n));
            }
        }
        list.iter().map(std::ffi::OsString::from).collect()
    });
    if main.is_none() {
        take_away(
            &fx,
            &fx.v.account("100#1").path().join("bindings-cache.wtf"),
        );
    }
    for (i, b) in accounts.iter().enumerate() {
        if b.is_none() {
            let name = format!("100#{}", i + 2);
            take_away(&fx, &fx.v.account(&name).path().join("bindings-cache.wtf"));
        }
    }
    fx
}

fn far_less(p: &linkstone_engine::Plan) -> Vec<&Question> {
    p.questions
        .iter()
        .filter(|q| matches!(q, Question::MainHasFarLess { .. }))
        .collect()
}

fn held(p: &linkstone_engine::Plan, fx: &Fx, i: usize) -> bool {
    p.accounts
        .iter()
        .find(|a| a.account == fx.acct(i))
        .unwrap()
        .notes
        .contains(&Note::CopyHeldBack {
            file: CopyFile::Keybinds,
            reason: HeldBack::MainHasFarLess,
        })
}

#[test]
fn n3_1_first_copy_boundary_9_of_20_asks_10_does_not() {
    let fx = first_copy(Some(9), &[Some(20)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert_eq!(
        far_less(&p),
        vec![&Question::MainHasFarLess {
            thing: CopyFile::Keybinds,
            account: fx.acct(1),
            theirs: 20,
            main: 9
        }]
    );
    assert!(p.can_apply(), "not blocking");
    assert!(held(&p, &fx, 1));
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", "bindings-cache.wtf"), binds(20));

    let fx = first_copy(Some(10), &[Some(20)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(far_less(&p).is_empty(), "{:?}", p.questions);
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", "bindings-cache.wtf"), binds(10));
}

/// The reset guard skips a UTF-8 byte-order mark: a main whose first line is a `bind ` or
/// `MACRO ` line right after one counts it. Counted without the skip, 10 binds would read
/// as 9 against the account's 20 (asks), and 3 macros as 2 against 6 (asks).
#[test]
fn n3_1_a_byte_order_mark_does_not_hide_the_first_line() {
    const BOM: &[u8] = b"\xEF\xBB\xBF";
    let with_bom = |body: Vec<u8>| [BOM, &body].concat();
    let bind_lines = |n: usize| -> Vec<u8> {
        (0..n)
            .flat_map(|i| format!("bind K{i} ACTION{i}\r\n").into_bytes())
            .collect()
    };
    let fx = first_copy(Some(0), &[Some(20)]);
    fx.v.account("100#1")
        .write("bindings-cache.wtf", &with_bom(bind_lines(10)));
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(far_less(&p).is_empty(), "{:?}", p.questions);
    assert!(!held(&p, &fx, 1));
    // The same main without the mark, one bind fewer: asks, so the boundary is real.
    fx.v.account("100#1")
        .write("bindings-cache.wtf", &bind_lines(9));
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert_eq!(far_less(&p).len(), 1, "{:?}", p.questions);

    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("macros-cache.txt", &with_bom(macros(3)));
        let a = v.add_account("100#2");
        a.write("macros-cache.txt", &macros(6));
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(
        !p.questions.iter().any(|q| matches!(
            q,
            Question::MainHasFarLess {
                thing: CopyFile::Macros,
                ..
            }
        )),
        "{:?}",
        p.questions
    );
}

#[test]
fn n3_1_main_missing_or_empty_asks_account_missing_or_tiny_never_does() {
    // The main has no keybinds file.
    let fx = first_copy(None, &[Some(30)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(p.questions.contains(&Question::MainHasFarLess {
        thing: CopyFile::Keybinds,
        account: fx.acct(1),
        theirs: 30,
        main: 0
    }));
    // An empty main file.
    let fx = first_copy(Some(0), &[Some(30)]);
    fx.v.account("100#1").write("bindings-cache.wtf", b"");
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert_eq!(far_less(&p).len(), 1, "{:?}", p.questions);
    // The account has no keybinds file: nothing to lose, never asks.
    let fx = first_copy(Some(2), &[None]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(far_less(&p).is_empty(), "{:?}", p.questions);
    // L4-1: a main with no binds at all asks whatever the account holds, even one.
    for theirs in [19, 3, 1] {
        let fx = first_copy(Some(0), &[Some(theirs)]);
        let p = fx.plan(&Request::new(RequestKind::Link));
        assert_eq!(far_less(&p).len(), 1, "{theirs}: {:?}", p.questions);
        assert!(held(&p, &fx, 1), "{theirs}");
    }
    // Neither has any: nothing to lose, never asks.
    let fx = first_copy(Some(0), &[Some(0)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(far_less(&p).is_empty(), "{:?}", p.questions);
}

#[test]
fn l4_1_keybinds_floor_is_ten_and_equal_or_default_files_never_ask() {
    // Floor 10: 2 against 10 asks, 2 against 9 and 2 against 3 do not.
    let fx = first_copy(Some(2), &[Some(10), Some(9), Some(3), Some(19)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    let left_out: Vec<usize> = (1..=4).filter(|&i| held(&p, &fx, i)).collect();
    assert_eq!(left_out, vec![1, 4], "{:?}", p.questions);
    // Exactly half is not "most": 5 against 10 does not ask, 4 does.
    let fx = first_copy(Some(5), &[Some(10)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(far_less(&p).is_empty(), "{:?}", p.questions);
    let fx = first_copy(Some(4), &[Some(10)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert_eq!(far_less(&p).len(), 1, "{:?}", p.questions);
    // A fresh licence against a fresh main: both at the game's defaults (no file, or the
    // same file) never asks.
    for (main, theirs) in [
        (None, None),
        (Some(0), None),
        (Some(12), Some(12)),
        (None, Some(0)),
    ] {
        let fx = first_copy(main, &[theirs]);
        let p = fx.plan(&Request::new(RequestKind::Link));
        assert!(
            p.questions.is_empty(),
            "{main:?} {theirs:?}: {:?}",
            p.questions
        );
    }
}

#[test]
fn l4_1_a_main_with_no_macros_asks_for_an_accounts_one_macro() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(
            "macros-cache.txt",
            b"
",
        );
        let a = v.add_account("100#2");
        a.write("macros-cache.txt", &macros(1));
        let b = v.add_account("100#3");
        b.write("macros-cache.txt", &macros(2));
        names(&["100#1", "100#2", "100#3"])
    });
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(
        p.questions.contains(&Question::MainHasFarLess {
            thing: CopyFile::Macros,
            account: fx.acct(2),
            theirs: 2,
            main: 0
        }),
        "{:?}",
        p.questions
    );
    let before_2 = read(&fx, "100#2", "macros-cache.txt");
    let before_3 = read(&fx, "100#3", "macros-cache.txt");
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", "macros-cache.txt"), before_2);
    assert_eq!(read(&fx, "100#3", "macros-cache.txt"), before_3);
}

#[test]
fn n3_1_only_the_accounts_that_trip_are_left_out_and_the_largest_is_named() {
    // Main 12: 40 and 60 trip (below half), 20 and 5 do not.
    let fx = first_copy(Some(12), &[Some(40), Some(5), Some(20), Some(60)]);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert_eq!(
        far_less(&p),
        vec![&Question::MainHasFarLess {
            thing: CopyFile::Keybinds,
            account: fx.acct(4),
            theirs: 60,
            main: 12
        }]
    );
    let left_out: Vec<usize> = (1..=4).filter(|&i| held(&p, &fx, i)).collect();
    assert_eq!(left_out, vec![1, 4]);
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 4, "{r:?}");
    assert_eq!(read(&fx, "100#2", "bindings-cache.wtf"), binds(40));
    assert_eq!(read(&fx, "100#5", "bindings-cache.wtf"), binds(60));
    assert_eq!(read(&fx, "100#3", "bindings-cache.wtf"), binds(12));
    assert_eq!(read(&fx, "100#4", "bindings-cache.wtf"), binds(12));
}

#[test]
fn n3_1_an_answer_about_something_else_is_ignored_and_an_answered_copy_never_asks_again() {
    let fx = first_copy(Some(3), &[Some(30)]);
    let p = fx.plan(&Request::new(RequestKind::Link).with_answers(Answers {
        copy_reset_main: vec![CopyFile::Macros],
        ..Answers::default()
    }));
    assert_eq!(far_less(&p).len(), 1, "{:?}", p.questions);
    assert!(held(&p, &fx, 1));
    // Answered: copied.
    let answered = Request::new(RequestKind::Link).with_answers(Answers {
        copy_reset_main: vec![CopyFile::Keybinds],
        ..Answers::default()
    });
    let p = fx.plan(&answered);
    assert!(far_less(&p).is_empty());
    assert!(!held(&p, &fx, 1));
    fx.exec(&p);
    assert_eq!(read(&fx, "100#2", "bindings-cache.wtf"), binds(3));
    // Copied once: from now on it is the ordinary before/now guard, which sees no loss.
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(p.questions.is_empty(), "{:?}", p.questions);
    // And the account's own file growing again (the game, at its logout) is not asked
    // about as a first copy either.
    fx.v.account("100#2")
        .write("bindings-cache.wtf", &binds(50));
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(far_less(&p).is_empty(), "{:?}", p.questions);
}

#[test]
fn n3_1_settings_missing_on_the_main_on_a_first_copy() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(SETTINGS_FILE, b"SET chatStyle \"im\"\r\n");
        let a = v.add_account("100#2");
        a.write(
            SETTINGS_FILE,
            b"SET cameraSmoothStyle \"4\"\r\nSET cameraYawA \"2\"\r\nSET chatStyle \"classic\"\r\n",
        );
        let b = v.add_account("100#3");
        b.write(SETTINGS_FILE, b"SET chatStyle \"classic\"\r\n");
        names(&["100#1", "100#2", "100#3"])
    });
    let groups = SettingGroups {
        camera: true,
        chat_options: true,
        ..SettingGroups::default()
    };
    let req = Request::new(RequestKind::Link)
        .with_share(no_files())
        .with_settings(groups);
    let p = fx.plan(&req);
    assert!(
        p.questions.contains(&Question::SettingsMissingOnMain {
            group: SettingsGroup::Camera,
            account: fx.acct(1),
            theirs: 2
        }),
        "{:?}",
        p.questions
    );
    let ap = p.accounts.iter().find(|a| a.account == fx.acct(1)).unwrap();
    assert!(ap.notes.contains(&Note::SettingsHeldBack {
        group: SettingsGroup::Camera,
        reason: HeldBack::MainHasFarLess
    }));
    let other = p.accounts.iter().find(|a| a.account == fx.acct(2)).unwrap();
    assert!(
        !other
            .notes
            .iter()
            .any(|n| matches!(n, Note::SettingsHeldBack { .. }))
    );
    fx.exec(&p);
    // Camera kept, chat options copied.
    assert_eq!(
        read(&fx, "100#2", SETTINGS_FILE),
        b"SET cameraSmoothStyle \"4\"\r\nSET cameraYawA \"2\"\r\nSET chatStyle \"im\"\r\n".to_vec()
    );
    assert_eq!(
        read(&fx, "100#3", SETTINGS_FILE),
        b"SET chatStyle \"im\"\r\n".to_vec()
    );
    // Answered: the camera settings go, as the main has none.
    fx.run(&req.clone().with_answers(Answers {
        copy_reset_settings: vec![SettingsGroup::Camera],
        ..Answers::default()
    }));
    assert_eq!(
        read(&fx, "100#2", SETTINGS_FILE),
        b"SET chatStyle \"im\"\r\n".to_vec()
    );
}

#[test]
fn n3_10_accounts_not_offered_are_named_with_the_reason() {
    use linkstone_engine::{NotOffered, before_linking_report};
    let (fx, op) = three_linked();
    let r = before_linking_report(&fx.platform, &fx.input).unwrap();
    assert_eq!(r.offered.len(), 2);
    // The adopted account: linked before Linkstone, nothing of its own was kept.
    assert_eq!(r.not_offered.len(), 1, "{r:?}");
    assert_eq!(r.not_offered[0].account, fx.acct(3));
    assert_eq!(r.not_offered[0].reason, NotOffered::LinkedBeforeLinkstone);

    // A restore point partly emptied by hand.
    let rps = fx.v.linkstone_dir().join("restore-points");
    let mut stack = vec![rps];
    let mut victim = None;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let t = e.file_type().unwrap();
            if t.is_dir() {
                stack.push(e.path());
            } else if t.is_file()
                && e.path().to_string_lossy().contains("100#2")
                && e.path().extension().is_some_and(|x| x == "lua")
            {
                victim = Some(e.path());
            }
        }
    }
    take_away(&fx, &victim.expect("a saved addon file of 100#2"));
    let r = before_linking_report(&fx.platform, &fx.input).unwrap();
    let e = r
        .not_offered
        .iter()
        .find(|n| n.account == fx.acct(1))
        .expect("named");
    assert_eq!(e.op, Some(op));
    assert!(
        matches!(e.reason, NotOffered::BackupPartial { have, total } if have < total),
        "{e:?}"
    );
    assert!(r.offered.iter().all(|b| b.account != fx.acct(1)));

    // The main changed since: both named with that reason.
    let (fx, _) = three_linked();
    fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    let mut input = fx.input.clone();
    input.main = Some(fx.acct(1));
    let r = before_linking_report(&fx.platform, &input).unwrap();
    assert!(r.offered.is_empty());
    let changed: Vec<_> = r
        .not_offered
        .iter()
        .filter(|n| n.reason == NotOffered::MainChangedSince)
        .map(|n| n.account.clone())
        .collect();
    assert_eq!(changed, vec![fx.acct(2)], "{r:?}");
}

/// N3-2 and N3-4 end to end: a main file with a byte-order mark before a camera line, and
/// a value that tries to carry a second setting past a lone carriage return. Neither
/// value is written; the account keeps its own, and nothing that must not travel arrives.
#[test]
fn n3_2_n3_4_loose_and_unsafe_main_lines_leave_the_account_as_it_was() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write(
            SETTINGS_FILE,
            b"\xEF\xBB\xBFSET cameraSmoothStyle \"4\"\r\nSET cameraView \"5\rSET AllowDangerousScripts \"1\"\r\nSET cameraYawA \"9\"\r\n",
        );
        let a = v.add_account("100#2");
        a.write(
            SETTINGS_FILE,
            b"SET cameraSmoothStyle \"0\"\r\nSET cameraView \"1\"\r\nSET cameraYawA \"2\"\r\n",
        );
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(
        &Request::new(RequestKind::Link)
            .with_share(no_files())
            .with_settings(camera()),
    );
    let ap = p.accounts.iter().find(|a| a.account == fx.acct(1)).unwrap();
    let c = &ap.settings[0].changes;
    assert_eq!(c.changed, vec!["cameraYawA".to_string()]);
    assert!(c.removed.is_empty(), "{c:?}");
    assert!(c.skipped.contains(&(
        "cameraSmoothStyle".to_string(),
        linkstone_engine::SkipReason::MalformedOnMain
    )));
    assert!(c.skipped.contains(&(
        "cameraView".to_string(),
        linkstone_engine::SkipReason::UnsafeValueOnMain
    )));
    fx.exec(&p);
    assert_eq!(
        read(&fx, "100#2", SETTINGS_FILE),
        b"SET cameraSmoothStyle \"0\"\r\nSET cameraView \"1\"\r\nSET cameraYawA \"9\"\r\n".to_vec()
    );
}

// ---------------------------------------------------------------------------------------
// A read-only config-cache.wtf: locked on purpose, left alone

fn camera_link() -> Request {
    Request::new(RequestKind::Link)
        .with_share(no_files())
        .with_settings(camera())
}

fn refused_read_only(p: &linkstone_engine::Plan) -> bool {
    p.accounts[1].notes.contains(&Note::SettingsFileRefused {
        on_main: false,
        reason: SettingsRefusal::ReadOnly,
    })
}

/// The account's file, made read-only by `lock`, is byte-identical and still read-only
/// afterwards, with the note and no question.
fn check_left_alone(fx: &Fx, still_read_only: impl Fn(&std::path::Path) -> bool) {
    let target = fx.v.account("100#2").path().join(SETTINGS_FILE);
    let p = fx.plan(&camera_link());
    assert!(refused_read_only(&p), "{:?}", p.accounts[1]);
    assert!(p.questions.is_empty(), "{:?}", p.questions);
    assert!(
        !p.accounts[1]
            .actions
            .iter()
            .any(|a| matches!(a, Action::CopySettings { .. })),
        "{:?}",
        p.accounts[1]
    );
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(read(fx, "100#2", SETTINGS_FILE), OWN_SETTINGS);
    assert!(still_read_only(&target));
    assert!(
        fx.faulty
            .log()
            .iter()
            .all(|c| c.op != linkstone_testkit::ops::CLEAR_READ_ONLY)
    );
}

#[test]
fn a_read_only_settings_file_on_the_account_is_left_alone() {
    // The attribute on Windows, no write bits on Linux, the Locked flag on macOS.
    let fx = two_accounts();
    let target = fx.v.account("100#2").path().join(SETTINGS_FILE);
    let g = fx.install.guard().clone();
    linkstone_testkit::portable::set_read_only(&g, &target, true);
    check_left_alone(&fx, |p| {
        Native::default().file_info(p).unwrap().attributes.read_only
    });
    linkstone_testkit::portable::set_read_only(&g, &target, false);
}

#[test]
fn a_locked_settings_file_on_the_account_is_left_alone_and_stays_locked() {
    let fx = two_accounts();
    let target = fx.v.account("100#2").path().join(SETTINGS_FILE);
    fx.faulty.lock_like_macos(&target);
    check_left_alone(&fx, |p| fx.faulty.is_locked_like_macos(p));
}

#[test]
fn a_read_only_main_settings_file_is_read_as_usual() {
    let fx = two_accounts();
    let main = fx.v.account("100#1").path().join(SETTINGS_FILE);
    let g = fx.install.guard().clone();
    linkstone_testkit::portable::set_read_only(&g, &main, true);
    let p = fx.plan(&camera_link());
    assert!(!refused_read_only(&p), "{:?}", p.accounts[1]);
    assert!(
        !p.accounts
            .iter()
            .flat_map(|a| &a.notes)
            .any(|n| matches!(n, Note::SettingsFileRefused { .. })),
        "{:?}",
        p.accounts
    );
    let r = fx.exec(&p);
    assert!(r.failed.is_empty(), "{r:?}");
    assert_ne!(read(&fx, "100#2", SETTINGS_FILE), OWN_SETTINGS, "merged");
    assert_eq!(read(&fx, "100#1", SETTINGS_FILE), MAIN_SETTINGS);
    linkstone_testkit::portable::set_read_only(&g, &main, false);
}
