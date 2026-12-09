//! The rehearsal's findings on a copy of a real install: A (files already identical to
//! the main's are confirmed in the journal), B (a bring back ends the copies it undid, in
//! the shared reading `records::copy_history`) and C (bring back allowed again once the
//! main is changed back; History says exactly what bring back accepts).
#![cfg(windows)]

mod common;

use common::*;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::{Fs, Native};
use linkstone_engine::records::{COPY_SAME, copy_history};
use linkstone_engine::{Blocker, NotUndoable, Request, RequestKind, exec, history, plan};

fn journal_contents(fx: &Fx) -> linkstone_core::journal::Contents {
    linkstone_core::journal::read(
        &Native::default(),
        &fx.v.linkstone_dir().join("journal.jsonl"),
    )
    .unwrap()
}

fn keybinds_only() -> ShareSet {
    ShareSet {
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

#[test]
fn a_identical_and_absent_files_are_confirmed_once_and_never_shown_as_changes() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        m.write("bindings-cache.wtf", b"binds\n");
        let a = v.shared_account("100#2", &m);
        a.write("bindings-cache.wtf", b"binds\n");
        names(&["100#1", "100#2"])
    });
    let req = Request::new(RequestKind::Update).with_share(keybinds_only());
    let p = fx.plan(&req);
    assert!(!p.changes_anything(), "a confirmation is not a change");
    let r = fx.exec(&p);
    assert!(r.done.is_empty(), "{r:?}");
    let facts = copy_history(&journal_contents(&fx));
    assert_eq!(facts.len(), 1);
    assert!(facts[0].same && facts[0].written_sha.is_none());
    // Not History: nothing changed on disk.
    assert!(history(&fx.platform, &fx.input).unwrap().entries.is_empty());
    let text = std::fs::read_to_string(fx.v.linkstone_dir().join("journal.jsonl")).unwrap();
    assert_eq!(
        text.matches(&format!("\"step\":\"{COPY_SAME}\",\"phase\":\"done\""))
            .count(),
        1
    );
    // Running again records nothing new.
    let len = Native::default()
        .read_file(&fx.v.linkstone_dir().join("journal.jsonl"))
        .unwrap()
        .len();
    fx.run(&req);
    assert_eq!(
        Native::default()
            .read_file(&fx.v.linkstone_dir().join("journal.jsonl"))
            .unwrap()
            .len(),
        len
    );
}

#[test]
fn b_bringing_back_an_update_ends_its_copies() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        names(&["100#1", "100#2"])
    });
    let req = Request::new(RequestKind::Link).with_share(keybinds_only());
    fx.run(&req);
    let first = copy_history(&journal_contents(&fx));
    fx.v.account("100#1")
        .write("bindings-cache.wtf", b"new binds\n");
    let up = fx.run(&Request::new(RequestKind::Update).with_share(keybinds_only()));
    assert_eq!(copy_history(&journal_contents(&fx)).len(), first.len() + 1);
    fx.run(&Request::new(RequestKind::BringBack { from: up.op }));
    // The account reads against the copy before the update again.
    assert_eq!(copy_history(&journal_contents(&fx)), first);
}

#[test]
fn c_bring_back_after_the_main_is_changed_back_and_history_agrees() {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.add_account("100#2");
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    let r1 = fx.run(&Request::new(RequestKind::Link).with_share(keybinds_only()));
    // Main to account 3 and leave it there: the link is refused, and History says why.
    fx.run(&Request::new(RequestKind::ChangeMain {
        new_main: fx.acct(2),
    }));
    let at3 = with_main(&fx, 2);
    let h = history(&fx.platform, &at3).unwrap();
    let e = h.entries.iter().find(|e| e.op == r1.op).unwrap();
    assert!(!e.undoable);
    assert_eq!(e.not_undoable, Some(NotUndoable::MainChangedSince));
    assert!(
        !e.restore_points.is_empty(),
        "its restore point is still listed"
    );
    let back = Request::new(RequestKind::BringBack { from: r1.op });
    let p = plan(&fx.platform, &at3, &back, fx.game.as_ref()).unwrap();
    assert!(p.blockers.contains(&Blocker::MainChangedSince));
    // And back to account 1: the main of record is what it was then; allowed again.
    let p = plan(
        &fx.platform,
        &at3,
        &Request::new(RequestKind::ChangeMain {
            new_main: fx.acct(0),
        }),
        fx.game.as_ref(),
    )
    .unwrap();
    exec(
        &fx.platform,
        &at3,
        &p,
        fx.game.as_ref(),
        &linkstone_engine::NullSink,
        &fast(),
    )
    .unwrap();
    let h = history(&fx.platform, &fx.input).unwrap();
    let e = h.entries.iter().find(|e| e.op == r1.op).unwrap();
    assert!(e.undoable, "{:?}", e.not_undoable);
    assert_eq!(e.not_undoable, None);
    let before = fx.snap();
    let r = fx.run(&back);
    assert!(r.done.contains(&fx.acct(1)), "{r:?}");
    assert!(fx.is_real(1), "account 2 has its own settings back");
    // The main's folder was never touched by the bring back.
    assert!(fx.is_real(0) && fx.linked_to(2, 0));
    linkstone_testkit::assert_nothing_lost(&before, &fx.snap());
    // Every History entry agrees with bring back.
    for e in history(&fx.platform, &fx.input).unwrap().entries {
        let p = fx.plan(&Request::new(RequestKind::BringBack { from: e.op }));
        let refused = p.blockers.contains(&Blocker::MainChangedSince);
        assert!(!(e.undoable && refused), "{e:?}");
    }
}

fn with_main(fx: &Fx, i: usize) -> linkstone_engine::VersionInput {
    let mut input = fx.input.clone();
    input.main = Some(fx.acct(i));
    input
}
