//! Tests for `docs/REVIEW-ENGINE-2.md`: N-1 (restore points never hold links), N-2 (a
//! main where existing links do not lead), and the Lows N-3, N-4, N-5, N-6, N-7, N-8, N-10.

mod common;

use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::*;
use linkstone_core::classify::Kind;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::{Fs, LinkOps, Native, Node};
use linkstone_engine::{
    Answers, Change, EngineError, Note, Question, Request, RequestKind, current_main,
};
use linkstone_testkit::{Fault, assert_nothing_lost, catch_crash, ops};

fn no_copies() -> ShareSet {
    ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

fn link() -> Request {
    Request::new(RequestKind::Link).with_share(no_copies())
}

fn mv(fx: &Fx, from: &Path, to: &Path) {
    let g = fx.install.guard();
    Native::default()
        .move_exclusive(&g.check(from), &g.check(to))
        .unwrap();
}

/// Account 2 has a link inside its settings to a folder outside the game.
fn with_inner_link() -> (Fx, std::path::PathBuf) {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let out = fx.install.elsewhere().join("SharedAddonData");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    linkstone_testkit::tree::write(fx.install.guard(), &out.join("big.lua"), b"data\n");
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(1).join("Linked"), &out);
    (fx, out)
}

fn the_point(fx: &Fx) -> std::path::PathBuf {
    let rp = fx.v.linkstone_dir().join("restore-points");
    std::fs::read_dir(&rp)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.join("files")
                .join("WTF")
                .join("Account")
                .join("100#2")
                .join("SavedVariables")
                .exists()
        })
        .expect("a restore point holding account 2's settings")
}

// ---------------------------------------------------------------------------------------
// N-1

#[test]
fn n1_links_are_taken_out_recorded_and_put_back() {
    let (fx, out) = with_inner_link();
    let before = fx.snap_accounts();
    let r = fx.run(&link());
    assert_eq!(r.done.len(), 1, "{r:?}");
    no_links_in_restore_points(&fx).unwrap();
    let point = the_point(&fx);
    let list = std::fs::read_to_string(point.join("links-taken-out.json")).unwrap();
    assert!(list.contains("Linked"));
    let text = std::fs::read_to_string(point.join("How to put this back.txt")).unwrap();
    assert!(
        text.contains("took those") && text.contains("pointed at"),
        "{text}"
    );
    // The outside folder was never touched.
    assert_eq!(
        Native::default().read_file(&out.join("big.lua")).unwrap(),
        b"data\n"
    );
    let r = fx.run(&Request::new(RequestKind::BringBack { from: r.op }));
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
    no_links_in_restore_points(&fx).unwrap();
}

#[test]
fn n1_a_link_planted_in_a_restore_point_is_never_brought_back() {
    // The reviewer's "re-pointed" experiment: a link inside the stored folder.
    let (fx, _) = with_inner_link();
    let r = fx.run(&link());
    let stored = the_point(&fx)
        .join("files")
        .join("WTF")
        .join("Account")
        .join("100#2")
        .join("SavedVariables");
    linkstone_testkit::tree::junction(fx.install.guard(), &stored.join("Planted"), &fx.p(0));
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    assert!(
        p.accounts[1].notes.contains(&Note::BackupHoldsLinks),
        "{:?}",
        p.accounts[1]
    );
    assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
}

#[test]
fn n1_a_missing_or_damaged_link_list_is_asked_about() {
    for damage in ["missing", "garbage", "another"] {
        let (fx, _) = with_inner_link();
        let before = fx.snap_accounts();
        let r = fx.run(&link());
        let list = the_point(&fx).join("links-taken-out.json");
        mv(
            &fx,
            &list,
            &fx.install.elsewhere().join(format!("list-{damage}")),
        );
        match damage {
            "garbage" => linkstone_testkit::tree::write(fx.install.guard(), &list, b"{not json"),
            "another" => linkstone_testkit::tree::write(
                fx.install.guard(),
                &list,
                br#"{"v":1,"id":"20200101-000000-00000000","links":[]}"#,
            ),
            _ => {}
        }
        let req = Request::new(RequestKind::BringBack { from: r.op });
        let p = fx.plan(&req);
        assert!(
            p.questions.contains(&Question::LinkRecordDamaged {
                account: fx.acct(1)
            }),
            "{damage}: {:?}",
            p.questions
        );
        assert!(!p.can_apply());
        // Answered: the history's own record is used, exactly.
        let r = fx.run(&req.with_answers(Answers {
            accept_changed_links: true,
            ..Answers::default()
        }));
        assert_eq!(r.done.len(), 1, "{damage}: {r:?}");
        assert_eq!(
            account_part(&fx.snap_accounts(), fx.folder(1)),
            account_part(&before, fx.folder(1)),
            "{damage}"
        );
    }
}

#[test]
fn l4_4_a_target_that_is_now_a_link_to_a_folder_is_not_called_not_a_folder() {
    let (fx, out) = with_inner_link();
    let r = fx.run(&link());
    // The recorded target is now a link (a symlink on Unix, a junction on Windows) to a
    // folder elsewhere.
    let real = fx.install.elsewhere().join("RealData");
    mv(&fx, &out, &real);
    linkstone_testkit::portable::link_like_linkstone(fx.install.guard(), &out, &real);
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    assert!(
        !p.accounts[1]
            .notes
            .iter()
            .any(|n| matches!(n, Note::LinkTargetNotAFolder { .. })),
        "{:?}",
        p.accounts[1]
    );
    // A link to a file still is "not a folder".
    let file = fx.install.elsewhere().join("a-file");
    linkstone_testkit::tree::write(
        fx.install.guard(),
        &file,
        b"file
",
    );
    #[cfg(unix)]
    {
        mv(&fx, &out, &fx.install.elsewhere().join("old-link"));
        std::os::unix::fs::symlink(&file, fx.install.guard().check(&out)).unwrap();
        let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
        assert!(
            p.accounts[1]
                .notes
                .iter()
                .any(|n| matches!(n, Note::LinkTargetNotAFolder { .. })),
            "{:?}",
            p.accounts[1]
        );
    }
}

#[test]
fn n1_a_target_that_is_no_longer_a_folder_comes_back_as_recorded_with_a_note() {
    let (fx, out) = with_inner_link();
    let before = fx.snap_accounts();
    let r = fx.run(&link());
    mv(&fx, &out, &fx.install.elsewhere().join("moved-away"));
    linkstone_testkit::tree::write(fx.install.guard(), &out, b"now a file\n");
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    assert!(
        p.accounts[1]
            .notes
            .iter()
            .any(|n| matches!(n, Note::LinkTargetNotAFolder { .. })),
        "{:?}",
        p.accounts[1]
    );
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 1, "{r:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
}

/// Crash right after account 2's settings moved into the restore point, then something
/// appears where they must go back.
fn crash_after_aside(fx: &Fx) {
    let p = fx.plan(&link());
    fx.faulty.reset();
    fx.faulty
        .inject_named(ops::MOVE_EXCLUSIVE, 1, Fault::CrashAfter);
    assert!(catch_crash(|| fx.exec(&p)).is_err());
    fx.faulty.reset();
}

#[test]
fn n1_n5_a_folder_holding_a_link_or_a_link_appearing_in_the_way_is_set_aside_safely() {
    // A folder holding a link appears where the old folder goes back.
    let (fx, _) = with_inner_link();
    let before = fx.snap();
    crash_after_aside(&fx);
    let intruder_target = fx.install.elsewhere().join("intruder-target");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &intruder_target);
    linkstone_testkit::tree::write(fx.install.guard(), &intruder_target.join("x.lua"), b"x\n");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &fx.p(1));
    linkstone_testkit::tree::write(fx.install.guard(), &fx.p(1).join("New.lua"), b"new\n");
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(1).join("Inner"), &intruder_target);
    let rep = fx.recover();
    assert!(rep.look_only.is_none(), "{rep:?}");
    assert_eq!(rep.put_back, vec![fx.acct(1)]);
    no_links_in_restore_points(&fx).unwrap();
    assert_nothing_lost(&before, &fx.snap());
    let rp = fx.v.linkstone_dir().join("restore-points");
    let notes: Vec<_> = std::fs::read_dir(&rp)
        .unwrap()
        .flat_map(|p| std::fs::read_dir(p.unwrap().path()).unwrap())
        .filter_map(|e| {
            let n = e.unwrap().file_name().to_string_lossy().into_owned();
            n.starts_with("appeared-").then_some(n)
        })
        .collect();
    assert_eq!(notes.len(), 1, "the link inside the newcomer is recorded");

    // A link appears there instead: moved aside beside, as a link, not followed.
    let (fx, _) = with_inner_link();
    crash_after_aside(&fx);
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(1), &fx.p(0));
    let main_before = linkstone_testkit::Snapshot::take(&fx.p(0));
    let rep = fx.recover();
    assert!(rep.look_only.is_none(), "{rep:?}");
    assert_eq!(rep.put_back, vec![fx.acct(1)]);
    no_links_in_restore_points(&fx).unwrap();
    assert!(fx.is_real(1));
    let beside =
        fx.v.accounts_dir()
            .join("100#2")
            .join("SavedVariables (appeared during the change)");
    assert!(matches!(
        Native::default().inspect(&beside),
        Ok(Node::DirLink(_))
    ));
    linkstone_testkit::assert_same(&main_before, &linkstone_testkit::Snapshot::take(&fx.p(0)));
}

#[test]
fn n1_crash_at_every_call_across_taking_out_and_putting_back_links() {
    // Link (links taken out) and bring back (links re-created), crashed at every call,
    // before and after.
    for kind in ["link", "bring back"] {
        let build = || {
            let (fx, _) = with_inner_link();
            let req = if kind == "link" {
                link()
            } else {
                let r = fx.run(&link());
                fx.faulty.reset();
                Request::new(RequestKind::BringBack { from: r.op })
            };
            (fx, req)
        };
        let (fx, req) = build();
        let p = fx.plan(&req);
        fx.faulty.reset();
        fx.exec(&p);
        let n = fx.faulty.calls();
        let clean_after = fx.snap_accounts();
        let all: Vec<usize> = if std::env::var_os("LINKSTONE_EXHAUSTIVE").is_some() {
            (1..=n).collect()
        } else {
            (1..=n).step_by((n / 14).max(1)).collect()
        };
        for k in all {
            for f in [Fault::Crash, Fault::CrashAfter] {
                let what = format!("{kind} {f:?} at {k}/{n}");
                let (fx, req) = build();
                let before_all = fx.snap();
                let before = fx.snap_accounts();
                let p = fx.plan(&req);
                fx.faulty.reset();
                fx.faulty.inject_at(k, f.clone());
                assert!(catch_crash(|| fx.exec(&p)).is_err(), "{what}");
                fx.faulty.reset();
                let rep = fx.recover();
                assert!(rep.look_only.is_none(), "{what}: {rep:?}");
                check(
                    &fx,
                    &Expect {
                        before_all: &before_all,
                        before: &before,
                        clean_after: &clean_after,
                        accounts: fx.input.accounts.iter().map(|a| a.folder.clone()).collect(),
                        all_or_nothing: false,
                        main_settings: Some(main_rel(&fx)),
                    },
                    &what,
                );
                let again = fx.recover();
                assert!(again.ops.is_empty() && again.swept == 0, "{what}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// N-2

/// The old script's setup: 100#1 holds the real folder, 100#3 and 100#4 link to it;
/// 100#2 has its own. No history.
fn old_setup(main: usize) -> Fx {
    Fx::with_main(
        |v| {
            let a = v.add_account("100#1");
            v.add_account("100#2");
            v.shared_account("100#3", &a);
            v.shared_account("100#4", &a);
            names(&["100#1", "100#2", "100#3", "100#4"])
        },
        Some(main),
    )
}

#[test]
fn n2_a_main_other_than_where_links_lead_needs_an_answer() {
    let fx = old_setup(1);
    let before = fx.snap();
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(
        p.questions.contains(&Question::OthersUseAnotherMain {
            account: fx.acct(0),
            count: 2
        }),
        "{:?}",
        p.questions
    );
    assert!(
        p.accounts[0]
            .notes
            .contains(&Note::UsedByOthers { count: 2 })
    );
    let e = fx.exec_err(&p);
    assert!(matches!(e, EngineError::NotApplicable { .. }));
    // R6-2: the refusal names the question by kind, never the account it is about.
    let text = e.to_string();
    assert!(text.contains("othersUseAnotherMain"), "{text}");
    assert!(!text.contains("100#"), "{text}");
    linkstone_testkit::assert_same(&before, &fx.snap());
    // Answered: everyone moves onto 100#2's settings; 100#1's are kept in a backup.
    let shared = linkstone_testkit::Snapshot::take(&fx.p(0)).contents();
    let r = fx.run(&Request::new(RequestKind::Link).with_answers(Answers {
        replace_shared: true,
        ..Answers::default()
    }));
    assert_eq!(r.done.len(), 3, "{r:?}");
    for i in [0, 2, 3] {
        assert!(fx.linked_to(i, 1), "account {i}");
    }
    assert_nothing_lost(&before, &fx.snap());
    let kept = linkstone_testkit::Snapshot::take(&fx.v.linkstone_dir()).contents();
    for (k, _) in shared {
        assert!(kept.contains_key(&k), "the old shared settings are kept");
    }
    // The answer is needed only once: the history now names the main.
    assert!(
        fx.plan(&Request::new(RequestKind::Link))
            .questions
            .is_empty()
    );
}

#[test]
fn n2_the_main_links_already_lead_to_needs_no_answer() {
    let fx = old_setup(0);
    let p = fx.plan(&Request::new(RequestKind::Link));
    assert!(p.questions.is_empty(), "{:?}", p.questions);
}

#[test]
fn n2_links_leading_to_two_different_accounts_ask_for_each() {
    let fx = Fx::with_main(
        |v| {
            let a = v.add_account("100#1");
            v.add_account("100#2");
            v.shared_account("100#3", &a);
            let c = v.add_account("100#5");
            v.shared_account("100#4", &c);
            names(&["100#1", "100#2", "100#3", "100#4", "100#5"])
        },
        Some(1),
    );
    let p = fx.plan(&Request::new(RequestKind::Link));
    for (who, count) in [(0usize, 1u32), (4, 1)] {
        assert!(
            p.questions.contains(&Question::OthersUseAnotherMain {
                account: fx.acct(who),
                count
            }),
            "{:?}",
            p.questions
        );
    }
}

// ---------------------------------------------------------------------------------------
// N-3, N-4, N-6, N-7, N-8, N-10

#[test]
fn n3_an_old_link_leading_into_the_game_is_asked_about() {
    // Account 2 shared account 3's settings (a split setup); taken over, then brought back.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let c = v.add_account("100#3");
        v.shared_account("100#2", &c);
        names(&["100#1", "100#2", "100#3"])
    });
    let r = fx.run(
        &Request::new(RequestKind::TakeOver)
            .with_share(no_copies())
            .with_answers(Answers {
                replace_shared: true,
                ..Answers::default()
            }),
    );
    assert_eq!(r.done.len(), 1, "{r:?}");
    let req = Request::new(RequestKind::BringBack { from: r.op });
    let p = fx.plan(&req);
    assert!(
        p.questions.contains(&Question::OldLinkLeadsIntoGame {
            account: fx.acct(1)
        }),
        "{:?}",
        p.questions
    );
    let r = fx.run(&req.with_answers(Answers {
        accept_changed_links: true,
        ..Answers::default()
    }));
    assert_eq!(r.done.len(), 1, "{r:?}");
    // Account 2 shares account 3's settings again, as it did.
    assert!(fx.linked_to(1, 2));
}

#[test]
fn n4_a_damaged_or_newer_manifest_is_never_brought_back() {
    for damage in ["garbage", "newer"] {
        let fx = Fx::new(|v| {
            v.add_account("100#1");
            v.add_account("100#2");
            names(&["100#1", "100#2"])
        });
        let r = fx.run(&link());
        let point = the_point(&fx);
        let manifest = point.join("manifest.json");
        let text = std::fs::read_to_string(&manifest).unwrap();
        mv(
            &fx,
            &manifest,
            &fx.install.elsewhere().join(format!("m-{damage}")),
        );
        let new = if damage == "newer" {
            text.replacen("\"v\": 1", "\"v\": 99", 1)
        } else {
            "{broken".to_string()
        };
        linkstone_testkit::tree::write(fx.install.guard(), &manifest, new.as_bytes());
        let before = fx.snap();
        let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
        assert!(
            p.accounts[1].notes.contains(&Note::BackupDamaged),
            "{damage}: {:?}",
            p.accounts[1]
        );
        assert!(!p.changes_anything());
        let _ = fx.exec_err(&p);
        linkstone_testkit::assert_same(&before, &fx.snap());
    }
}

#[test]
fn n6_two_accounts_naming_one_folder_by_case() {
    let fx = Fx::new(|v| {
        v.add_account("MAINACCT");
        v.add_account("100#3");
        // "mainacct" is the same folder on NTFS.
        names(&["MAINACCT", "mainacct", "100#3"])
    });
    let main_before = linkstone_testkit::Snapshot::take(&fx.p(0));
    let p = fx.plan(&link());
    if !fx.v.accounts_dir().join("mainacct").exists() {
        // A case-sensitive volume (Linux; a case-sensitive APFS volume): "mainacct" is
        // simply not there, so it is not included, and the main is still untouched.
        assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
        let r = fx.exec(&p);
        assert_eq!(r.done, vec![fx.acct(2)]);
        linkstone_testkit::assert_same(&main_before, &linkstone_testkit::Snapshot::take(&fx.p(0)));
        return;
    }
    assert!(
        p.accounts[1].notes.contains(&Note::SameFolderAsAnother),
        "{:?}",
        p.accounts[1]
    );
    assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
    let r = fx.exec(&p);
    assert_eq!(r.done, vec![fx.acct(2)]);
    linkstone_testkit::assert_same(&main_before, &linkstone_testkit::Snapshot::take(&fx.p(0)));
}

#[test]
fn n7_a_look_only_probe_never_turns_a_run_away() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    fx.run(&link());
    let lock = fx.v.linkstone_dir().join("lock");
    let stop = Arc::new(AtomicBool::new(false));
    let probe = {
        let stop = stop.clone();
        let lock = lock.clone();
        std::thread::spawn(move || {
            let n = Native::default();
            while !stop.load(Ordering::SeqCst) {
                let _ = n.lock_held(&lock);
            }
        })
    };
    for _ in 0..40 {
        let p = fx.plan(&Request::new(RequestKind::Update));
        let mut p = p;
        // The probe may make the plan's own look see "another window" for an instant.
        p.blockers.clear();
        match linkstone_engine::exec(
            &fx.platform,
            &fx.input,
            &p,
            fx.game.as_ref(),
            &linkstone_engine::NullSink,
            &fast(),
        ) {
            Ok(_) | Err(EngineError::StalePlan { .. }) => {}
            Err(e) => panic!("refused while only probed: {e}"),
        }
    }
    stop.store(true, Ordering::SeqCst);
    probe.join().unwrap();
}

#[test]
fn n8_a_start_up_tidy_never_names_a_main() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    fx.run(&link());
    // A leftover temp file of an unknown operation, tidied by recovery.
    let op = linkstone_core::model::OpId::new();
    let t =
        fx.v.accounts_dir()
            .join("100#2")
            .join(linkstone_core::model::temp_names::for_file(
                OsStr::new("bindings-cache.wtf"),
                op,
            ));
    linkstone_testkit::tree::write(fx.install.guard(), &t, b"half\n");
    let mut stale = fx.input.clone();
    stale.main = Some(fx.acct(1));
    let rep = linkstone_engine::recover(
        &fx.platform,
        &stale,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
    )
    .unwrap();
    assert_eq!(rep.swept, 1);
    assert_eq!(
        current_main(&fx.platform, &fx.input).unwrap(),
        Some(fx.acct(0))
    );
    let journal = std::fs::read_to_string(fx.v.linkstone_dir().join("journal.jsonl")).unwrap();
    let sweep = journal
        .lines()
        .find(|l| l.contains("\"kind\":\"sweep\""))
        .expect("a sweep begin record");
    assert!(sweep.contains("\"main\":null"), "{sweep}");
}

#[test]
fn n10_a_folder_of_only_the_games_files_is_labelled_honestly() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let a = v.add_account_without_settings("100#2");
        linkstone_testkit::tree::mkdir(v.guard(), &a.settings());
        a.write_setting("Blizzard_EditMode.lua", b"-- layout\n");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&Request::new(RequestKind::Fix).with_accounts([fx.acct(1)]));
    assert_eq!(p.accounts[1].found, Some(Kind::RealWithContent));
    fx.exec(&p);
    let manifest = std::fs::read_to_string(the_point(&fx).join("manifest.json")).unwrap();
    assert!(
        manifest.contains("interface files the game saved"),
        "{manifest}"
    );
}

// ---------------------------------------------------------------------------------------
// Third review N3-13

#[test]
fn n3_13_an_inner_link_that_now_leads_into_the_game_is_asked_about() {
    // A link inside account 2's settings led outside the game when it was taken out. By
    // the time of bring back its target folder has been replaced by a link to the main's
    // settings: re-creating it would make part of account 2's folder write into the main.
    let (fx, out) = with_inner_link();
    let r = fx.run(&link());
    assert_eq!(r.done.len(), 1, "{r:?}");
    mv(
        &fx,
        &out,
        &fx.install.elsewhere().join("SharedAddonData-old"),
    );
    linkstone_testkit::tree::junction(fx.install.guard(), &out, &fx.p(0));
    let back = Request::new(RequestKind::BringBack { from: r.op }).with_share(no_copies());
    let p = fx.plan(&back);
    assert!(
        p.questions.contains(&Question::OldLinkLeadsIntoGame {
            account: fx.acct(1)
        }),
        "{:?}",
        p.questions
    );
    // Answered: it comes back exactly as recorded.
    let p = fx.plan(&back.with_answers(Answers {
        accept_changed_links: true,
        ..Answers::default()
    }));
    assert!(p.can_apply(), "{:?} {:?}", p.blockers, p.questions);
}
