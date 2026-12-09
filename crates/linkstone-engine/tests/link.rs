//! Every request kind on the test kit's fixture situations, run cleanly, with
//! `Snapshot` checks: nothing lost, the main untouched, each account as it was or
//! correctly done. FAILURE-MODES test list items 4, 5, 6, 7, 8, 17, 20, 22, 24.

mod common;

use linkstone_testkit::portable::set_read_only;

use std::ffi::OsString;

use common::*;
use linkstone_core::classify::Kind;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::{LinkOps, Native, Node};
use linkstone_engine::{
    Answers, Blocker, Change, CopyFile, Note, Question, Request, RequestKind, Winner, history,
};
use linkstone_testkit::{Snapshot, assert_nothing_lost, assert_same};

fn plain() -> Fx {
    Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", b"main binds\n");
        v.add_account("100#2");
        v.add_account_without_settings("100#3");
        v.empty_settings_account("100#4");
        names(&["100#1", "100#2", "100#3", "100#4"])
    })
}

fn link() -> Request {
    Request::new(RequestKind::Link)
}

#[test]
fn link_plain_accounts_backs_up_links_and_copies() {
    let fx = plain();
    let before = fx.snap();
    let main_before = Snapshot::take(&fx.p(0));
    let p = fx.plan(&link());
    assert!(p.can_apply(), "{:?}", p.blockers);
    let a2 = &p.accounts[1];
    assert_eq!(a2.found, Some(Kind::RealWithContent));
    assert_eq!(a2.change, Change::Link);
    assert!(a2.loses.contains(&linkstone_engine::Loss::AddonSettings));
    assert!(a2.loses.contains(&linkstone_engine::Loss::Keybinds));
    assert_eq!(p.accounts[2].found, Some(Kind::Absent));
    assert_eq!(p.accounts[3].found, Some(Kind::RealEmpty));
    // Planning changes nothing.
    assert_same(&before, &fx.snap());

    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 3, "{r:?}");
    for i in 1..4 {
        assert!(fx.linked_to(i, 0), "account {i} not linked");
    }
    assert_same(&main_before, &Snapshot::take(&fx.p(0)));
    assert_nothing_lost(&before, &fx.snap());
    // Keybinds were copied, the old ones kept in a backup.
    let n = Native::default();
    let a2_binds = fx.v.account("100#2").path().join("bindings-cache.wtf");
    assert_eq!(
        linkstone_core::platform::Fs::read_file(&n, &a2_binds).unwrap(),
        b"main binds\n"
    );
    // cache.md5 never touched (CP-06).
    let md5 = fx.v.account("100#2").path().join("cache.md5");
    assert_eq!(
        linkstone_core::platform::Fs::read_file(&n, &md5).unwrap(),
        b"100#2 cache.md5\n"
    );
    assert_eq!(fx.journal_unfinished(), 0);
    assert_eq!(fx.recover().ops.len(), 0);

    // A second link run changes nothing on disk.
    let again = fx.snap_accounts();
    let p2 = fx.plan(&link());
    assert!(!p2.changes_anything(), "{:?}", p2.accounts);
    fx.exec(&p2);
    assert_same(&again, &fx.snap_accounts());

    let h = history(&fx.platform, &fx.input).unwrap();
    assert_eq!(h.entries.len(), 1);
    assert!(h.entries[0].undoable);
    assert_eq!(h.entries[0].backup, linkstone_engine::BackupState::Ok);
}

#[test]
fn old_tool_setup_is_adopted_without_a_backup_and_its_folders_listed() {
    // FAILURE-MODES test 4 (EX-01, EX-02).
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.old_tool_shared_account("100#2", &m, "20240101");
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    let before = fx.snap_accounts();
    let req = link().with_share(ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    });
    let p = fx.plan(&req);
    assert_eq!(p.accounts[1].change, Change::AlreadyLinked);
    assert!(
        p.accounts[1]
            .notes
            .contains(&Note::OlderBackups { count: 1 })
    );
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 2);
    assert_same(&before, &fx.snap_accounts());
    let h = history(&fx.platform, &fx.input).unwrap();
    assert_eq!(h.older_backups.len(), 1);
    assert_eq!(h.older_backups[0].files, 3);
    assert_eq!(h.entries[0].backup, linkstone_engine::BackupState::None);
    // Adopted: the journal has `adopted` records.
    let j = std::fs::read_to_string(fx.v.linkstone_dir().join("journal.jsonl")).unwrap();
    assert_eq!(
        j.matches("\"step\":\"adopted\",\"phase\":\"done\"").count(),
        2
    );
}

#[test]
fn broken_selflink_loop_file_and_readonly_links_are_relinked() {
    // EX-05, EX-12, EX-14, PM-03 (test 20: read-only link removal), test 8.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.broken_link_account("100#2");
        v.self_link_account("100#3");
        v.loop_accounts("100#4", "100#5");
        v.link_to_file_account("100#6");
        v.stray_file_account("100#7");
        v.read_only_shared_account("100#8", &m);
        let (_a, _o) = v.outside_shared_account("100#9");
        names(&[
            "100#1", "100#2", "100#3", "100#4", "100#5", "100#6", "100#7", "100#8", "100#9",
        ])
    });
    let before = fx.snap();
    let p = fx.plan(&link());
    for i in [1, 2, 3, 4, 5] {
        assert_eq!(p.accounts[i].found, Some(Kind::Broken), "account {i}");
    }
    assert_eq!(p.accounts[6].found, Some(Kind::File));
    assert_eq!(p.accounts[7].found, Some(Kind::SharedWithMain));
    assert_eq!(p.accounts[8].found, Some(Kind::SharedOutside));
    assert!(p.questions.contains(&Question::TakeOver {
        account: fx.acct(8)
    }));
    let r = fx.exec(&p);
    assert!(r.failed.is_empty() && r.needs_attention.is_empty(), "{r:?}");
    for i in 1..=6 {
        assert!(fx.linked_to(i, 0), "account {i}");
    }
    // The read-only link was healthy: adopted, untouched.
    assert!(fx.linked_to(7, 0));
    // Outside link left alone until answered (EX-16).
    assert!(!fx.linked_to(8, 0));
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(fx.recover().swept, 0);
    no_leftovers(&fx.snap_accounts()).unwrap();
}

#[test]
fn take_over_records_the_old_target_and_undo_brings_it_back() {
    // Ruling 11, EX-16, test 17 (undo, undo of undo).
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.outside_shared_account("100#2");
        names(&["100#1", "100#2"])
    });
    let before = fx.snap();
    let before_acc = fx.snap_accounts();
    let r = fx.run(&Request::new(RequestKind::TakeOver));
    assert_eq!(r.done, vec![fx.acct(1)]);
    assert!(fx.linked_to(1, 0));
    assert_nothing_lost(&before, &fx.snap());
    let linked = fx.snap_accounts();
    // Bring back: the old outside link returns.
    let back = Request::new(RequestKind::BringBack { from: r.op });
    let pv = fx.plan(&back);
    assert_eq!(pv.accounts[1].change, Change::BringBack);
    let r2 = fx.exec(&pv);
    assert_eq!(r2.done.len(), 1, "{r2:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before_acc, fx.folder(1))
    );
    // Undo of the undo: linked to the main again.
    let r3 = fx.run(&Request::new(RequestKind::BringBack { from: r2.op }));
    assert_eq!(r3.done.len(), 1, "{r3:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&linked, fx.folder(1))
    );
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn account_folder_link_is_never_touched_and_the_main_is_safe() {
    // FAILURE-MODES test 2 (EX-09, E20) through the engine.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.account_folder_link("100#2", &m);
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let before = fx.snap();
    let main_before = Snapshot::take(&fx.p(0));
    let p = fx.plan(&link());
    assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
    // Account 3 is K1 (not K4): the linked account folder is not "another account's P".
    assert_eq!(p.accounts[2].found, Some(Kind::RealWithContent));
    let r = fx.exec(&p);
    assert_eq!(r.done, vec![fx.acct(2)]);
    assert_same(&main_before, &Snapshot::take(&fx.p(0)));
    assert_nothing_lost(&before, &fx.snap());
    for kind in [
        RequestKind::UnlinkAll,
        RequestKind::Update,
        RequestKind::Fix,
    ] {
        let p = fx.plan(&Request::new(kind));
        assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
    }
}

#[test]
fn a_linked_wtf_or_account_folder_refuses_the_version() {
    // Test 3 (EX-10).
    let fx = Fx::new(|vv| {
        vv.add_account("100#1");
        vv.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    // WTF\Account moved elsewhere by another tool, a link left in its place.
    let wtf_acc = fx.v.accounts_dir();
    let moved = fx.install.elsewhere().join("AccountMoved");
    mv(&fx, &wtf_acc, &moved);
    linkstone_testkit::tree::junction(fx.install.guard(), &wtf_acc, &moved);
    let p = fx.plan(&link());
    assert!(
        p.blockers.contains(&Blocker::MovedByAnotherTool),
        "{:?}",
        p.blockers
    );
    assert!(!p.can_apply());
}

#[test]
fn main_that_is_a_link_or_missing_is_refused() {
    // Test 7 (EX-08).
    let fx = Fx::new(|v| {
        let other = v.add_account("100#2");
        let m = v.add_account_without_settings("100#1");
        linkstone_testkit::tree::junction(v.guard(), &m.settings(), &other.settings());
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link());
    assert!(
        p.blockers.contains(&Blocker::MainIsLink {
            shared_with: Some(fx.acct(1))
        }),
        "{:?}",
        p.blockers
    );
    let fx = Fx::new(|v| {
        v.broken_link_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    assert!(fx.plan(&link()).blockers.contains(&Blocker::MainMissing));
    let fx = Fx::new(|v| {
        let (_a, _) = v.outside_shared_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    assert!(
        fx.plan(&link())
            .blockers
            .contains(&Blocker::MainIsLink { shared_with: None })
    );
}

#[test]
fn fix_after_a_game_update_and_after_playing_while_unlinked() {
    // Test 6 (EX-06, EX-07), EX-11 chain.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        v.add_account("100#4");
        names(&["100#1", "100#2", "100#3", "100#4"])
    });
    fx.run(&link());
    // A "game update" leaves an empty folder at 2; 3 is played and saves its own; 4 is
    // re-pointed through 2 by hand (chain).
    let n = Native::default();
    let p2 = fx.p(1);
    let stored = |p: &std::path::Path| match n.inspect(p).unwrap() {
        Node::DirLink(l) => l.stored_target,
        _ => panic!(),
    };
    n.remove_dir_link(&p2, &stored(&p2)).unwrap();
    linkstone_testkit::tree::mkdir(fx.install.guard(), &p2);
    let p3 = fx.p(2);
    n.remove_dir_link(&p3, &stored(&p3)).unwrap();
    linkstone_testkit::tree::mkdir(fx.install.guard(), &p3);
    linkstone_testkit::tree::write(fx.install.guard(), &p3.join("Details.lua"), b"new play\n");
    let p4 = fx.p(3);
    n.remove_dir_link(&p4, &stored(&p4)).unwrap();
    let p5 = fx.p(1);
    let _ = p5;
    let before = fx.snap();
    let p = fx.plan(&Request::new(RequestKind::Fix));
    assert!(
        p.accounts[1].notes.contains(&Note::EmptyFolder),
        "{:?}",
        p.accounts[1]
    );
    assert!(p.accounts[2].notes.contains(&Note::SavedWhileSharingOff));
    assert_eq!(p.accounts[3].found, Some(Kind::Absent));
    let r = fx.exec(&p);
    assert_eq!(r.done.len(), 3, "{r:?}");
    for i in 1..4 {
        assert!(fx.linked_to(i, 0));
    }
    assert_nothing_lost(&before, &fx.snap());
    // The played-while-off settings are in a labelled restore point.
    let rp = fx.v.linkstone_dir().join("restore-points");
    let found = std::fs::read_dir(&rp)
        .unwrap()
        .filter_map(|e| std::fs::read_to_string(e.unwrap().path().join("manifest.json")).ok())
        .any(|m| m.contains("saved while sharing was off"));
    assert!(found);
}

#[test]
fn chain_is_repointed_directly() {
    // EX-11.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        let mid = v.shared_account("100#3", &m);
        let a = v.add_account_without_settings("100#2");
        linkstone_testkit::tree::junction(v.guard(), &a.settings(), &mid.settings());
        names(&["100#1", "100#2", "100#3"])
    });
    let p = fx.plan(&Request::new(RequestKind::Fix));
    assert!(p.accounts[1].notes.contains(&Note::SharedWithAccount {
        account: Some(fx.acct(2)),
        chain: true
    }));
    fx.exec(&p);
    let n = Native::default();
    match n.inspect(&fx.p(1)).unwrap() {
        // Windows stores the main's final path; Unix stores the text relative to the
        // account's own folder (MAC.md 3), which must lead straight to the main.
        Node::DirLink(l) if cfg!(windows) => assert!(
            l.stored_target
                .to_string_lossy()
                .ends_with("100#1\\SavedVariables")
        ),
        Node::DirLink(l) => assert_eq!(
            std::path::Path::new(&l.stored_target),
            std::path::Path::new("../100#1/SavedVariables")
        ),
        _ => panic!(),
    }
}

#[test]
fn update_copies_only_changed_files_and_by_hash() {
    // Test 24 (CP-01, CP-02, CP-14), MC-06.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        names(&["100#1", "100#2"])
    });
    fx.run(&link());
    let n = Native::default();
    let main_dir = fx.v.account("100#1");
    // Same bytes rewritten: not a change.
    main_dir.write("bindings-cache.wtf", b"100#1 bindings-cache.wtf\n");
    let p = fx.plan(&Request::new(RequestKind::Update));
    assert!(!p.changes_anything(), "{:?}", p.accounts[1]);
    // A changed macro file and an emptied keybinds file.
    main_dir.write("macros-cache.txt", b"new macros\n");
    main_dir.write("bindings-cache.wtf", b"");
    mv(
        &fx,
        &main_dir.path().join("edit-mode-cache-account.txt"),
        &fx.install.elsewhere().join("layout"),
    );
    let p = fx.plan(&Request::new(RequestKind::Update));
    let a = &p.accounts[1];
    assert!(a.notes.contains(&Note::MainFileEmpty {
        file: CopyFile::Keybinds
    }));
    assert!(a.notes.contains(&Note::MainFileMissing {
        file: CopyFile::HudLayout
    }));
    assert_eq!(
        a.actions
            .iter()
            .filter(|x| matches!(x, linkstone_engine::Action::CopyFile { .. }))
            .count(),
        1
    );
    let before = fx.snap();
    fx.exec(&p);
    let macros = fx.v.account("100#2").path().join("macros-cache.txt");
    assert_eq!(
        linkstone_core::platform::Fs::read_file(&n, &macros).unwrap(),
        b"new macros\n"
    );
    assert_nothing_lost(&before, &fx.snap());
    // C0 and C3 records for the scan crate.
    let j = std::fs::read_to_string(fx.v.linkstone_dir().join("journal.jsonl")).unwrap();
    assert!(j.contains("\"step\":\"C0\""));
    assert!(j.contains("\"step\":\"C3\",\"phase\":\"done\""));
    assert!(j.contains("\"thing\":\"macros\""));
}

#[test]
fn read_only_and_hidden_targets_and_a_read_only_source() {
    // Test 20 (CP-08, CP-09), test 21 (CP-10).
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("macros-cache.txt", b"main macros\n");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let n = Native::default();
    // Read-only the way each OS does it: the attribute on Windows, the Locked flag on
    // macOS, no write bits on Linux.
    let g = fx.install.guard();
    let ro = fx.v.account("100#2").path().join("macros-cache.txt");
    set_read_only(g, &ro, true);
    let src = fx.v.account("100#1").path().join("bindings-cache.wtf");
    // 3's keybinds are a hard link to the main's: already the same (CP-10). Linked before
    // the source is made read-only: macOS refuses a new hard link to a Locked file.
    let hl = fx.v.account("100#3").path().join("bindings-cache.wtf");
    mv(&fx, &hl, &fx.install.elsewhere().join("old-binds"));
    std::fs::hard_link(&src, g.check(&hl)).unwrap();
    set_read_only(g, &src, true);
    let p = fx.plan(&link());
    assert!(p.questions.contains(&Question::ReplaceReadOnly {
        account: fx.acct(1),
        file: CopyFile::Macros
    }));
    let before = fx.snap();
    fx.exec(&p);
    assert_eq!(
        linkstone_core::platform::Fs::read_file(&n, &ro).unwrap(),
        b"100#2 macros-cache.txt\n",
        "read-only file replaced without asking"
    );
    // The copy of a read-only source is not read-only (CP-09).
    let copied = fx.v.account("100#2").path().join("bindings-cache.wtf");
    let info = linkstone_core::platform::Fs::file_info(&n, &copied).unwrap();
    assert!(!info.attributes.read_only);
    // The hard-linked target was skipped and the main's file is unchanged.
    assert_eq!(
        linkstone_core::platform::Fs::read_file(&n, &src).unwrap(),
        b"100#1 bindings-cache.wtf\n"
    );
    assert_nothing_lost(&before, &fx.snap());
    // Answered: replaced, the read-only original kept in the restore point.
    let req = link().with_answers(Answers {
        replace_read_only: vec![(fx.acct(1), CopyFile::Macros)],
        ..Answers::default()
    });
    let before = fx.snap();
    fx.run(&req);
    assert_eq!(
        linkstone_core::platform::Fs::read_file(&n, &ro).unwrap(),
        b"main macros\n"
    );
    assert_nothing_lost(&before, &fx.snap());
    set_read_only(fx.install.guard(), &src, false);
}

#[test]
fn change_main_back_and_forth() {
    // MC-01, MC-06: the shared settings move; every account keeps them.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    let main_content = Snapshot::take(&fx.p(0)).contents();
    let before = fx.snap();
    let r = fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    assert_eq!(r.new_main, Some(fx.acct(1)));
    assert!(fx.is_real(1));
    assert_eq!(Snapshot::take(&fx.p(1)).contents(), main_content);
    assert!(fx.linked_to(0, 1) && fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
    // And back.
    let mut input = fx.input.clone();
    input.main = Some(fx.acct(1));
    let p = linkstone_engine::plan(
        &fx.platform,
        &input,
        &Request::new(RequestKind::ChangeMain {
            new_main: fx.acct(0),
        }),
        fx.game.as_ref(),
    )
    .unwrap();
    assert!(p.can_apply(), "{:?}", p.blockers);
    linkstone_engine::exec(
        &fx.platform,
        &input,
        &p,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
        &fast(),
    )
    .unwrap();
    assert!(fx.is_real(0));
    assert_eq!(Snapshot::take(&fx.p(0)).contents(), main_content);
    assert!(fx.linked_to(1, 0) && fx.linked_to(2, 0));
    assert_nothing_lost(&before, &fx.snap());
    no_leftovers(&fx.snap_accounts()).unwrap();
}

#[test]
fn change_main_when_the_new_main_has_its_own_settings() {
    // MC-02 both answers.
    for winner in [Winner::Current, Winner::NewMainsOwn] {
        let fx = Fx::new(|v| {
            let m = v.add_account("100#1");
            v.add_account("100#2");
            v.shared_account("100#3", &m);
            names(&["100#1", "100#2", "100#3"])
        });
        let own = Snapshot::take(&fx.p(1)).contents();
        let shared = Snapshot::take(&fx.p(0)).contents();
        let req = Request::new(RequestKind::ChangeMain {
            new_main: fx.acct(1),
        });
        let p = fx.plan(&req);
        assert!(p.questions.contains(&Question::Winner {
            new_main: fx.acct(1)
        }));
        assert!(!p.can_apply());
        let before = fx.snap();
        fx.run(&req.clone().with_answers(Answers {
            winner: Some(winner),
            ..Answers::default()
        }));
        let now = Snapshot::take(&fx.p(1)).contents();
        assert_eq!(
            now,
            if winner == Winner::Current {
                shared
            } else {
                own
            }
        );
        assert!(fx.linked_to(0, 1) && fx.linked_to(2, 1));
        assert_nothing_lost(&before, &fx.snap());
    }
}

#[test]
fn unlink_all_then_link_again() {
    // UN-04, UN-03.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let main_content = Snapshot::take(&fx.p(0)).contents();
    let before = fx.snap();
    let p = fx.plan(&Request::new(RequestKind::UnlinkAll));
    assert!(p.needed_bytes > 100 * 1024 * 1024);
    let r = fx.exec(&p);
    assert_eq!(r.done, vec![fx.acct(1)]);
    assert!(fx.is_real(1));
    assert_eq!(Snapshot::take(&fx.p(1)).contents(), main_content);
    assert_nothing_lost(&before, &fx.snap());
    let r = fx.run(&link());
    assert_eq!(r.done.len(), 2, "{r:?}");
    assert!(fx.linked_to(1, 0) && fx.linked_to(2, 0));
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn bring_back_in_any_order() {
    // Test 17: undo in reverse, forward and mixed order across three operations.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let s0 = fx.snap_accounts();
    let r1 = fx.run(&link());
    let s1 = fx.snap_accounts();
    let r2 = fx.run(&Request::new(RequestKind::UnlinkAll));
    let s2 = fx.snap_accounts();
    let _ = s2;
    let r3 = fx.run(&link());
    let before = fx.snap();
    // Bring back op 1's backup (the account's own settings) while it is linked now.
    let b1 = fx.run(&Request::new(RequestKind::BringBack { from: r1.op }));
    assert_eq!(b1.done.len(), 1, "{b1:?}");
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&s0, fx.folder(1))
    );
    // Then op 3's (the unlinked copy it replaced).
    let b3 = fx.run(&Request::new(RequestKind::BringBack { from: r3.op }));
    assert_eq!(b3.done.len(), 1, "{b3:?}");
    assert!(fx.is_real(1));
    // Then op 2's (the link it replaced): linked again.
    let b2 = fx.run(&Request::new(RequestKind::BringBack { from: r2.op }));
    assert_eq!(b2.done.len(), 1, "{b2:?}");
    assert!(fx.linked_to(1, 0));
    // Op 1's files came back with its first bring back; the link is op 2's.
    let p_only = |snap: &linkstone_testkit::Snapshot| {
        account_part(
            snap,
            &std::path::Path::new(fx.folder(1))
                .join("SavedVariables")
                .into_os_string(),
        )
    };
    assert_eq!(p_only(&fx.snap_accounts()), p_only(&s1));
    assert_nothing_lost(&before, &fx.snap());
    // Op 1's restore point was used by a bring back: History says "moved back on <date>"
    // by that bring back, not "partly missing" (departure 9).
    let h = history(&fx.platform, &fx.input).unwrap();
    let e1 = h.entries.iter().find(|e| e.op == r1.op).unwrap();
    assert_eq!(e1.backup, linkstone_engine::BackupState::Ok);
    assert_eq!(e1.moved_back.len(), 1);
    assert_eq!(e1.moved_back[0].by, b1.op);
    assert!(e1.moved_back[0].files > 0);
    assert!(h.stored_bytes > 0);
}

#[test]
fn missing_and_partial_restore_points() {
    // Test 18 (EX-19, EX-20).
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let r = fx.run(&link());
    let rp = fx.v.linkstone_dir().join("restore-points");
    let points: Vec<_> = std::fs::read_dir(&rp)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(points.len(), 2);
    // One point partly missing: one addon file deleted by the user.
    let victim = points
        .iter()
        .find(|p| {
            p.join("files")
                .join("WTF")
                .join("Account")
                .join("100#2")
                .exists()
        })
        .unwrap()
        .clone();
    mv(
        &fx,
        &victim
            .join("files")
            .join("WTF")
            .join("Account")
            .join("100#2")
            .join("SavedVariables")
            .join("Details.lua"),
        &fx.install.elsewhere().join("deleted-by-user"),
    );
    let h = history(&fx.platform, &fx.input).unwrap();
    assert!(matches!(
        h.entries[0].backup,
        linkstone_engine::BackupState::Partial { .. }
    ));
    let req = Request::new(RequestKind::BringBack { from: r.op });
    let p = fx.plan(&req);
    assert!(
        p.questions
            .iter()
            .any(|q| matches!(q, Question::AcceptPartial { .. }))
    );
    assert!(!p.can_apply());
    let before = fx.snap();
    let r2 = fx.run(&req.clone().with_answers(Answers {
        accept_partial: true,
        ..Answers::default()
    }));
    assert_eq!(r2.done.len(), 2, "{r2:?}");
    assert_nothing_lost(&before, &fx.snap());
    // Both restore points of the first link moved away: missing.
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let r = fx.run(&link());
    let rp = fx.v.linkstone_dir().join("restore-points");
    let away = fx.install.elsewhere().join("moved-backups");
    mv(&fx, &rp, &away);
    linkstone_testkit::tree::mkdir(fx.install.guard(), &rp);
    let h = history(&fx.platform, &fx.input).unwrap();
    assert_eq!(h.entries[0].backup, linkstone_engine::BackupState::Missing);
    assert!(!h.entries[0].undoable);
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    assert!(!p.can_apply() || !p.changes_anything(), "{p:?}");
}

#[test]
fn odd_names_survive_link_and_undo() {
    // Test 22 for account folders and their files (FS-08 to FS-11).
    let odd = [
        "100#2 [x] %TEMP%",
        "Ünïcødé 😀",
        "TRAILING.",
        "CON",
        "LEGACYNAME",
    ];
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let mut n = vec![OsString::from("100#1")];
        for o in odd {
            v.add_account(o);
            n.push(OsString::from(o));
        }
        n
    });
    let before = fx.snap();
    let r = fx.run(&link());
    assert_eq!(r.done.len(), odd.len(), "{r:?}");
    for i in 1..=odd.len() {
        assert!(fx.linked_to(i, 0), "{:?}", fx.folder(i));
    }
    let r2 = fx.run(&Request::new(RequestKind::BringBack { from: r.op }));
    assert_eq!(r2.done.len(), odd.len());
    for i in 1..=odd.len() {
        assert!(fx.is_real(i));
    }
    assert_nothing_lost(&before, &fx.snap());
}

/// A user's move, by an exclusive rename inside the test folder.
fn mv(fx: &Fx, from: &std::path::Path, to: &std::path::Path) {
    use linkstone_core::platform::Fs;
    let g = fx.install.guard();
    Native::default()
        .move_exclusive(&g.check(from), &g.check(to))
        .unwrap();
}
