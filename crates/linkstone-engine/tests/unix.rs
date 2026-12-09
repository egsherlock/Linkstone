//! The engine on Unix where its behaviour differs from Windows (MAC.md 3, 9): symlinks with
//! relative text, a link to a file, an empty-text link (macOS), Finder's `.DS_Store`, the
//! Locked flag (macOS), an account folder that is a symlink, a game folder reached through
//! a symlinked parent (the firmlink stand-in), and links made by other tools.
//! The crash and fault suites on a volume without an exclusive rename are in `crash.rs`.
#![cfg(unix)]

mod common;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use common::*;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::{Fs, Identity, LinkOps, Native, Node};
use linkstone_engine::{Change, EngineError, Note, Request, RequestKind};
use linkstone_testkit::portable::{ds_store, link_like_linkstone, relative_text, set_read_only};
use linkstone_testkit::{Snapshot, assert_nothing_lost, assert_same};

fn n() -> Native {
    Native::default()
}

fn link() -> Request {
    Request::new(RequestKind::Link).with_share(no_copies())
}

fn no_copies() -> ShareSet {
    ShareSet {
        keybinds: false,
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

fn stored(p: &Path) -> OsString {
    match n().inspect(p).unwrap() {
        Node::DirLink(l) => l.stored_target,
        other => panic!("not a link at {}: {other:?}", p.display()),
    }
}

/// The link at account `i` holds the text Linkstone writes on Unix (relative from the
/// account's own folder) and leads to account `main`'s settings by identity.
fn relative_to_main(fx: &Fx, i: usize, main: usize) {
    let text = PathBuf::from(stored(&fx.p(i)));
    assert_eq!(text, relative_text(&fx.p(i), &fx.p(main)), "account {i}");
    assert!(fx.linked_to(i, main), "account {i} does not lead to {main}");
}

#[test]
fn link_writes_relative_text_that_leads_to_the_main() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    fx.run(&link());
    relative_to_main(&fx, 1, 0);
    relative_to_main(&fx, 2, 0);
    assert_eq!(stored(&fx.p(1)), OsString::from("../100#1/SavedVariables"));
}

#[test]
fn after_a_change_of_main_every_link_leads_to_the_new_main() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    fx.run(&link());
    let main_content = Snapshot::take(&fx.p(0)).contents();
    let r = fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(1),
    }));
    assert_eq!(r.new_main, Some(fx.acct(1)));
    assert!(fx.is_real(1));
    assert_eq!(Snapshot::take(&fx.p(1)).contents(), main_content);
    relative_to_main(&fx, 0, 1);
    relative_to_main(&fx, 2, 1);
}

#[test]
fn bring_back_recreates_the_recorded_relative_text_exactly() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let r1 = fx.run(&link());
    let recorded = stored(&fx.p(1));
    // Undo the link (account 2's own folder comes back), then undo that undo.
    let r2 = fx.run(&Request::new(RequestKind::BringBack { from: r1.op }));
    assert!(fx.is_real(1));
    fx.run(&Request::new(RequestKind::BringBack { from: r2.op }));
    assert_eq!(stored(&fx.p(1)), recorded);
    relative_to_main(&fx, 1, 0);
}

#[test]
fn a_symlink_to_a_file_at_the_settings_path_is_broken_and_fixed() {
    // A link to a file is a broken link (K6), never a stray file moved into a backup
    // with the link inside it (N-1).
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.link_to_file_account("100#2");
        names(&["100#1", "100#2"])
    });
    let file = fx.v.account("100#2").path().join("bindings-cache.wtf");
    let file_before = n().hash_file(&file).ok();
    let p = fx.plan(&Request::new(RequestKind::Fix));
    assert!(
        p.accounts[1]
            .notes
            .iter()
            .any(|x| matches!(x, Note::Broken { .. })),
        "{:?}",
        p.accounts[1]
    );
    let before = fx.snap();
    fx.exec(&p);
    assert!(fx.linked_to(1, 0));
    relative_to_main(&fx, 1, 0);
    assert_eq!(n().hash_file(&file).ok(), file_before);
    no_links_in_restore_points(&fx).unwrap();
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn an_empty_text_link_is_fixed_and_never_brought_back() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        if v.empty_text_link_account("100#2").is_none() {
            // Linux refuses an empty link text: account 2 has no settings folder.
            eprintln!("this OS refuses an empty link text; the macOS case is not run");
        }
        names(&["100#1", "100#2"])
    });
    if !matches!(n().inspect(&fx.p(1)), Ok(Node::DirLink(_))) {
        return;
    }
    assert!(stored(&fx.p(1)).is_empty());
    let r = fx.run(&Request::new(RequestKind::Fix));
    relative_to_main(&fx, 1, 0);
    // Bring back would put the empty link back: it cannot be made, so the name is left
    // free and the plan says so.
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    assert!(
        p.accounts[1].notes.contains(&Note::LinkNotRecreated),
        "{:?}",
        p.accounts[1]
    );
    let r2 = fx.exec(&p);
    assert!(r2.failed.is_empty(), "{r2:?}");
    assert_eq!(n().inspect(&fx.p(1)).unwrap(), Node::Absent);
    assert_eq!(fx.journal_unfinished(), 0);
}

#[test]
fn a_ds_store_alone_is_an_empty_settings_folder_on_macos() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let a = v.empty_settings_account("100#2");
        ds_store(v.guard(), &a.settings());
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link());
    // Only macOS treats .DS_Store as Finder's litter; elsewhere it is a file. An empty
    // folder never linked before still goes into a backup, its .DS_Store with it
    // (`Note::EmptyFolder` is only for a folder found where a link used to be).
    let empty = p.accounts[1].found == Some(linkstone_core::classify::Kind::RealEmpty);
    assert_eq!(empty, cfg!(target_os = "macos"), "{:?}", p.accounts[1]);
    assert_eq!(
        p.accounts[1].loses.is_empty(),
        cfg!(target_os = "macos"),
        "{:?}",
        p.accounts[1]
    );
    let before = fx.snap();
    fx.exec(&p);
    assert!(fx.linked_to(1, 0));
    assert_nothing_lost(&before, &fx.snap());
}

/// The `.DS_Store` files under the version's restore points.
fn ds_stores_in_restore_points(fx: &Fx) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![fx.v.linkstone_dir().join("restore-points")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let ft = e.file_type().unwrap();
            if ft.is_dir() {
                stack.push(e.path());
            } else if e.file_name() == ".DS_Store" {
                out.push(e.path());
            }
        }
    }
    out
}

#[test]
fn finder_rewriting_a_ds_store_in_a_backup_does_not_make_it_partial_on_macos() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        let a = v.add_account("100#2");
        ds_store(v.guard(), &a.settings());
        names(&["100#1", "100#2"])
    });
    let r = fx.run(&link());
    let kept = ds_stores_in_restore_points(&fx);
    assert_eq!(kept.len(), 1, "the .DS_Store moved with its folder");
    // Finder opens the backup and rewrites its .DS_Store.
    linkstone_testkit::tree::write(fx.install.guard(), &kept[0], b"rewritten by Finder, longer");
    let p = fx.plan(&Request::new(RequestKind::BringBack { from: r.op }));
    let partial = p.accounts[1]
        .notes
        .iter()
        .any(|x| matches!(x, Note::BackupPartial { .. }));
    assert_eq!(partial, !cfg!(target_os = "macos"), "{:?}", p.accounts[1]);
    if cfg!(target_os = "macos") {
        let before = fx.snap();
        let r2 = fx.exec(&p);
        assert!(r2.failed.is_empty(), "{r2:?}");
        assert!(fx.is_real(1));
        assert_nothing_lost(&before, &fx.snap());
    }
}

#[test]
fn a_ds_store_written_after_planning_does_not_make_the_plan_stale_on_macos() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let p = fx.plan(&link());
    // Finder opens the account's settings folder between the review and the change.
    ds_store(fx.install.guard(), &fx.p(1));
    let out = linkstone_engine::exec(
        &fx.platform,
        &fx.input,
        &p,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
        &fast(),
    );
    if cfg!(target_os = "macos") {
        let r = out.expect("not stale on macOS");
        assert!(r.failed.is_empty(), "{r:?}");
        assert!(fx.linked_to(1, 0));
    } else {
        assert!(matches!(out, Err(EngineError::StalePlan { .. })), "{out:?}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_locked_settings_folder_is_put_back_and_said_to_be_locked() {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let g = fx.install.guard().clone();
    set_read_only(&g, &fx.p(1), true);
    let before = fx.snap_accounts();
    let r = fx.run(&link());
    set_read_only(&g, &fx.p(1), false);
    assert_eq!(r.done, vec![fx.acct(2)], "{r:?}");
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(
        r.failed[0].cause,
        Some(linkstone_engine::InUseCause::Locked),
        "{r:?}"
    );
    assert_eq!(r.failed[0].code, linkstone_core::ErrorCode::AccessDenied);
    assert!(r.failed[0].rolled_back);
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
}

#[test]
fn a_locked_file_to_replace_is_asked_about_then_replaced() {
    // CP-08 with each OS's read-only: Locked flag (macOS), no write bits (Linux).
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("macros-cache.txt", b"main macros\n");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let g = fx.install.guard().clone();
    let target = fx.v.account("100#2").path().join("macros-cache.txt");
    set_read_only(&g, &target, true);
    let req = Request::new(RequestKind::Link);
    let p = fx.plan(&req);
    assert!(
        p.questions
            .iter()
            .any(|q| matches!(q, linkstone_engine::Question::ReplaceReadOnly { .. })),
        "{:?}",
        p.questions
    );
    let r = fx.run(&req.with_answers(linkstone_engine::Answers {
        replace_read_only: vec![(fx.acct(1), linkstone_engine::CopyFile::Macros)],
        ..Default::default()
    }));
    assert!(r.failed.is_empty(), "{r:?}");
    assert_eq!(std::fs::read(&target).unwrap(), b"main macros\n");
    // The new file is a fresh one: never Locked or read-only.
    let info = linkstone_core::platform::Fs::file_info(&n(), &target).unwrap();
    assert!(!info.attributes.read_only);
}

#[test]
fn an_account_folder_that_is_a_symlink_is_left_alone() {
    // EX-09: P seen through it would be the main itself (TESTED E20).
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.account_folder_link("100#2", &m);
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    let main_before = Snapshot::take(fx.v.account("100#1").path());
    let p = fx.plan(&link());
    assert!(matches!(p.accounts[1].change, Change::NotIncluded { .. }));
    assert!(p.accounts[1].notes.contains(&Note::AccountFolderIsLink));
    fx.exec(&p);
    assert!(fx.linked_to(2, 0));
    assert_same(&main_before, &Snapshot::take(fx.v.account("100#1").path()));
    // The account folder link itself is still there, unchanged.
    assert!(matches!(
        n().inspect(fx.v.account("100#2").path()),
        Ok(Node::DirLink(_))
    ));
}

#[test]
fn a_game_folder_reached_through_a_symlinked_parent_works() {
    // The firmlink stand-in: /Applications is reached through another spelling. The
    // version folder's own path goes through a link; everything below it is real.
    let mut fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        names(&["100#1", "100#2"])
    });
    let via = fx.install.elsewhere().join("Applications");
    std::os::unix::fs::symlink(fx.install.root(), fx.install.guard().check(&via)).unwrap();
    let real_main = n().identity(&fx.p(0)).unwrap();
    fx.input.folder = via.join("_retail_");
    let r = fx.run(&link());
    assert!(r.failed.is_empty(), "{r:?}");
    let p1 = via
        .join("_retail_")
        .join("WTF")
        .join("Account")
        .join("100#2")
        .join("SavedVariables");
    assert_eq!(n().identity(&p1).unwrap(), real_main);
    // The text is relative, so it does not depend on which spelling was used.
    assert_eq!(stored(&p1), OsString::from("../100#1/SavedVariables"));
}

#[test]
fn links_made_by_other_tools_are_adopted_with_their_text_unchanged() {
    // EX-01: absolute text (the old script's way) and relative text are both kept exactly.
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        let c = v.add_account_without_settings("100#3");
        link_like_linkstone(v.guard(), &c.settings(), &m.settings());
        names(&["100#1", "100#2", "100#3"])
    });
    let abs = stored(&fx.p(1));
    let rel = stored(&fx.p(2));
    assert!(Path::new(&abs).is_absolute() && !Path::new(&rel).is_absolute());
    let p = fx.plan(&link());
    assert!(
        p.accounts[1].notes.contains(&Note::AlreadyLinked),
        "{:?}",
        p.accounts[1]
    );
    assert!(
        p.accounts[2].notes.contains(&Note::AlreadyLinked),
        "{:?}",
        p.accounts[2]
    );
    fx.exec(&p);
    assert_eq!(stored(&fx.p(1)), abs);
    assert_eq!(stored(&fx.p(2)), rel);
}

// ---------------------------------------------------------------------------------------
// Third review N3-8 and N3-9

#[test]
fn n3_8_a_lock_or_journal_that_is_a_link_makes_the_version_look_only() {
    for name in ["lock", "journal.jsonl"] {
        let fx = Fx::new(|v| {
            v.add_account("100#1");
            v.add_account("100#2");
            names(&["100#1", "100#2"])
        });
        fx.run(&link());
        let ls = fx.v.linkstone_dir();
        let outside = fx.install.elsewhere().join(format!("outside-{name}"));
        let at = fx.install.guard().check(&ls.join(name));
        let existing = n().file_info(&at).unwrap();
        n().remove_own_file(&at, existing.identity).unwrap();
        std::os::unix::fs::symlink(&outside, &at).unwrap();
        let rep = fx.recover();
        assert!(rep.look_only.is_some(), "{name}: {rep:?}");
        let p = linkstone_engine::plan(&fx.platform, &fx.input, &link(), fx.game.as_ref());
        if let Ok(p) = p {
            let out = linkstone_engine::exec(
                &fx.platform,
                &fx.input,
                &p,
                fx.game.as_ref(),
                &linkstone_engine::NullSink,
                &fast(),
            );
            assert!(out.is_err(), "{name}: ran through a linked {name}");
        }
        assert!(
            !outside.exists(),
            "{name}: the link's target was created or written"
        );
    }
}

#[test]
fn n3_9_an_interrupted_fallback_move_leaves_no_shared_file_in_a_backup() {
    // On a volume without an exclusive rename a file moves as "link the new name, then
    // remove the old". Cut off in between, both names are one file. Recovery must remove
    // the backup's name, so the restore point never shares a file with the live folder.
    use std::os::unix::fs::MetadataExt;
    let build = || {
        Fx::new_on(
            |v| {
                v.add_account("100#1");
                v.stray_file_account("100#2");
                names(&["100#1", "100#2"])
            },
            linkstone_testkit::FaultyPlatform::native_without_exclusive_rename(),
        )
    };
    // Find the move of the stray file in a clean run.
    let dry = build();
    let req = Request::new(RequestKind::Link).with_share(no_copies());
    let p = dry.plan(&req);
    dry.faulty.reset();
    dry.exec(&p);
    let moves = dry.faulty.moves();
    let stray = dry.p(1);
    let nth = moves
        .iter()
        .position(|(from, _)| from == &stray)
        .expect("the stray file was moved")
        + 1;
    // Crash just before that move, then leave the state the fallback leaves when cut off
    // after its link: the same file at both names.
    let fx = build();
    let before = fx.snap_accounts();
    let p = fx.plan(&req);
    fx.faulty.reset();
    fx.faulty.inject_named(
        linkstone_testkit::ops::MOVE_EXCLUSIVE,
        nth,
        linkstone_testkit::Fault::Crash,
    );
    let crashed = linkstone_testkit::catch_crash(|| {
        linkstone_engine::exec(
            &fx.platform,
            &fx.input,
            &p,
            fx.game.as_ref(),
            &linkstone_engine::NullSink,
            &fast(),
        )
    });
    assert!(crashed.is_err());
    let to = fx.faulty.moves().last().unwrap().1.clone();
    std::fs::hard_link(fx.p(1), fx.install.guard().check(&to)).unwrap();
    assert_eq!(std::fs::metadata(fx.p(1)).unwrap().nlink(), 2);
    fx.faulty.reset();
    let rep = fx.recover();
    assert!(rep.look_only.is_none(), "{rep:?}");
    assert!(!to.exists(), "the backup's second name was left");
    assert_eq!(std::fs::metadata(fx.p(1)).unwrap().nlink(), 1);
    assert_eq!(
        account_part(&fx.snap_accounts(), fx.folder(1)),
        account_part(&before, fx.folder(1))
    );
    no_links_in_restore_points(&fx).unwrap();
    assert_eq!(fx.journal_unfinished(), 0);
}
