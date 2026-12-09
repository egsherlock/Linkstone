//! The crash suite of ARCHITECTURE 7.2 and FAILURE-MODES test list items 11, 12 and 15:
//! for each request kind, count the mutating calls of a clean run, then for every call N
//! crash before it and after it, run recovery and assert the invariants; crash inside
//! recovery at every one of its calls and recover again; inject failures (access denied,
//! disk full, sharing violation, destination exists) at every call and assert a clean
//! per-account roll-back.
//!
//! Two depths:
//! - `cargo test -p linkstone-engine`: a representative sample of crash and failure
//!   points per request kind (about two minutes for the whole engine suite).
//! - `LINKSTONE_EXHAUSTIVE=1 cargo test -p linkstone-engine`: every crash point in both
//!   forms, crashes inside recovery at every one of its calls for 16 exec points spread
//!   over each run, and every failure at every call (CI runs this; about 15 minutes).

mod common;

use std::ffi::OsString;

use common::*;
use linkstone_core::model::ShareSet;
use linkstone_core::platform::{LinkOps, Native, Node};
use linkstone_engine::{
    Answers, EngineError, ExecReport, NullSink, Request, RequestKind, Winner, exec, recover,
};
use linkstone_testkit::{Fault, Snapshot, catch_crash};

/// `LINKSTONE_EXHAUSTIVE=1` (read by the tests only) runs every point.
fn exhaustive() -> bool {
    std::env::var_os("LINKSTONE_EXHAUSTIVE").is_some_and(|v| v != "0")
}

/// Every call 1..=n when exhaustive; otherwise about `sample` calls spread evenly over the
/// run, always including the first and the last.
fn points(n: usize, sample: usize) -> Vec<usize> {
    if exhaustive() || n <= sample {
        return (1..=n).collect();
    }
    let mut out: Vec<usize> = (0..sample)
        .map(|i| 1 + i * (n - 1) / (sample - 1))
        .collect();
    out.dedup();
    out
}

struct Scenario {
    name: &'static str,
    build: fn() -> (Fx, Request),
    all_or_nothing: bool,
}

/// Plan, then arm a fault, then exec (planning makes no mutating calls, so the count of a
/// clean run starts at exec).
fn exec_with(
    fx: &Fx,
    req: &Request,
    fault: Option<(usize, Fault)>,
) -> Result<Result<ExecReport, EngineError>, linkstone_testkit::SimulatedCrash> {
    let p = fx.plan(req);
    assert!(p.can_apply(), "{:?} {:?}", p.blockers, p.questions);
    fx.faulty.reset();
    if let Some((k, f)) = fault {
        fx.faulty.inject_at(k, f);
    }
    catch_crash(|| {
        exec(
            &fx.platform,
            &fx.input,
            &p,
            fx.game.as_ref(),
            &NullSink,
            &fast(),
        )
    })
}

struct Baseline {
    n: usize,
    clean_after: linkstone_testkit::Snapshot,
    accounts: Vec<OsString>,
}

fn baseline(s: &Scenario) -> Baseline {
    let (fx, req) = (s.build)();
    let r = exec_with(&fx, &req, None).expect("no crash").expect("exec");
    assert!(
        r.failed.is_empty() && r.needs_attention.is_empty(),
        "{}: {r:?}",
        s.name
    );
    let n = fx.faulty.calls();
    Baseline {
        n,
        clean_after: fx.snap_accounts(),
        accounts: fx.input.accounts.iter().map(|a| a.folder.clone()).collect(),
    }
}

fn expect<'a>(
    s: &Scenario,
    b: &'a Baseline,
    before_all: &'a Snapshot,
    before: &'a Snapshot,
    fx: &Fx,
) -> Expect<'a> {
    Expect {
        before_all,
        before,
        clean_after: &b.clean_after,
        accounts: b.accounts.clone(),
        all_or_nothing: s.all_or_nothing,
        main_settings: Some(main_rel(fx)),
    }
}

/// Recovery a second time changes nothing.
fn recover_is_idempotent(fx: &Fx, what: &str) {
    let snap = fx.snap();
    let again = fx.recover();
    assert!(
        again.ops.is_empty() && again.swept == 0,
        "{what}: second recovery did work: {again:?}"
    );
    linkstone_testkit::assert_same(&snap, &fx.snap());
    assert_eq!(
        fx.journal_unfinished(),
        0,
        "{what}: journal still has unfinished work"
    );
}

fn crash_every_call(s: &Scenario) -> usize {
    let b = baseline(s);
    assert!(b.n > 0);
    for k in points(b.n, 12) {
        for fault in [Fault::Crash, Fault::CrashAfter] {
            let what = format!("{} crash {:?} at {k}/{}", s.name, fault, b.n);
            let (fx, req) = (s.build)();
            let before_all = fx.snap();
            let before = fx.snap_accounts();
            let out = exec_with(&fx, &req, Some((k, fault.clone())));
            assert!(out.is_err(), "{what}: did not crash");
            fx.faulty.reset();
            let rep = fx.recover();
            assert!(
                rep.look_only.is_none(),
                "{what}: recovery went look-only: {rep:?}"
            );
            check(&fx, &expect(s, &b, &before_all, &before, &fx), &what);
            recover_is_idempotent(&fx, &what);
        }
    }
    b.n
}

/// Crash exec at every call, then crash recovery at every call of its own, then recover.
fn crash_during_recovery(s: &Scenario) -> (usize, usize) {
    let b = baseline(s);
    let mut total = 0;
    // Every recovery call is crashed (both forms) for exec crash points spread over the
    // whole run; every exec crash point itself is covered by `crash_every_call`.
    let exec_points = if exhaustive() {
        let stride = (b.n / 16).max(1);
        (1..=b.n).step_by(stride).collect()
    } else {
        points(b.n, 3)
    };
    for k in exec_points {
        for fault in [Fault::Crash, Fault::CrashAfter] {
            let mut j = 1;
            loop {
                let what = format!("{} exec crash at {k}, recovery {:?} at {j}", s.name, fault);
                let (fx, req) = (s.build)();
                let before_all = fx.snap();
                let before = fx.snap_accounts();
                assert!(exec_with(&fx, &req, Some((k, Fault::Crash))).is_err());
                fx.faulty.reset();
                fx.faulty.inject_at(j, fault.clone());
                let first =
                    catch_crash(|| recover(&fx.platform, &fx.input, fx.game.as_ref(), &NullSink));
                fx.faulty.reset();
                if first.is_ok() {
                    // Recovery finished before call j: every call of it has been tried.
                    break;
                }
                total += 1;
                let rep = fx.recover();
                assert!(rep.look_only.is_none(), "{what}: look-only: {rep:?}");
                check(&fx, &expect(s, &b, &before_all, &before, &fx), &what);
                recover_is_idempotent(&fx, &what);
                j += 1;
            }
        }
    }
    (b.n, total)
}

/// Inject an error at every call; the run must end with each account put back exactly
/// or finished, and failed accounts exactly as they were.
fn fail_every_call(s: &Scenario) {
    let b = baseline(s);
    let faults = [
        Fault::access_denied(),
        Fault::disk_full(),
        Fault::sharing_violation(),
        Fault::already_exists(),
    ];
    for k in points(b.n, 6) {
        for fault in &faults {
            let what = format!("{} {:?} at {k}/{}", s.name, fault, b.n);
            let (fx, req) = (s.build)();
            let before_all = fx.snap();
            let before = fx.snap_accounts();
            let out = exec_with(&fx, &req, Some((k, fault.clone()))).expect("no crash");
            fx.faulty.reset();
            if let Ok(r) = &out {
                if r.needs_attention.is_empty() {
                    assert_eq!(fx.journal_unfinished(), 0, "{what}: {r:?}");
                }
                // Accounts reported as put back are exactly as they were.
                for f in &r.failed {
                    if f.rolled_back {
                        let folder = OsString::from(&f.account.0);
                        assert_eq!(
                            account_part(&fx.snap_accounts(), &folder),
                            account_part(&before, &folder),
                            "{what}: {:?} reported put back but changed",
                            f.account
                        );
                    }
                }
            }
            // The app runs recovery at its next start; it must leave everything sound.
            let rep = fx.recover();
            assert!(rep.look_only.is_none(), "{what}: look-only {rep:?}");
            check(&fx, &expect(s, &b, &before_all, &before, &fx), &what);
            recover_is_idempotent(&fx, &what);
        }
    }
}

// ---------------------------------------------------------------------------------------
// Scenarios

fn link_accounts(v: &linkstone_testkit::Version) -> Vec<OsString> {
    let m = v.add_account("100#1");
    m.write("macros-cache.txt", b"main macros\n");
    v.add_account("100#2");
    v.add_account_without_settings("100#3");
    v.broken_link_account("100#4");
    v.old_tool_shared_account("100#5", &m, "20240101");
    names(&["100#1", "100#2", "100#3", "100#4", "100#5"])
}

fn sc_link() -> (Fx, Request) {
    let fx = Fx::new(link_accounts);
    inner_link(&fx, 1);
    (fx, Request::new(RequestKind::Link).with_share(binds_only()))
}

/// A link inside account `i`'s settings to a folder outside the game (second review N-1:
/// taken out before the folder goes into a restore point, put back with it).
fn inner_link(fx: &Fx, i: usize) {
    let out = fx.install.elsewhere().join(format!("inner-{i}"));
    linkstone_testkit::tree::mkdir(fx.install.guard(), &out);
    linkstone_testkit::tree::write(
        fx.install.guard(),
        &out.join("data.lua"),
        b"data
",
    );
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(i).join("Linked"), &out);
}

/// Crash fixtures copy one file kind; every copy rule has its own tests in `link.rs`.
fn binds_only() -> ShareSet {
    ShareSet {
        macros: false,
        hud_layout: false,
        ..ShareSet::default()
    }
}

fn linked(fx: &Fx) -> ExecReport {
    let r = exec_with(
        fx,
        &Request::new(RequestKind::Link).with_share(binds_only()),
        None,
    )
    .expect("no crash")
    .expect("setup link");
    fx.faulty.reset();
    r
}

fn sc_fix() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    linked(&fx);
    let n = Native::default();
    for (i, own) in [(1, false), (2, true)] {
        let p = fx.p(i);
        let Node::DirLink(l) = n.inspect(&p).unwrap() else {
            panic!()
        };
        n.remove_dir_link(&p, &l.stored_target).unwrap();
        linkstone_testkit::tree::mkdir(fx.install.guard(), &p);
        if own {
            linkstone_testkit::tree::write(fx.install.guard(), &p.join("Details.lua"), b"own\n");
        }
    }
    (fx, Request::new(RequestKind::Fix))
}

fn sc_update() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        v.add_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    linked(&fx);
    let m = fx.v.account("100#1");
    m.write("bindings-cache.wtf", b"changed binds\n");
    (
        fx,
        Request::new(RequestKind::Update).with_share(binds_only()),
    )
}

/// Chosen settings merged into two accounts' `config-cache.wtf` (one replaced in place,
/// one gaining lines) along with a keybinds copy, in one run.
fn sc_update_settings() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    linked(&fx);
    fx.v.account("100#1").write(
        "config-cache.wtf",
        b"SET cameraSmoothStyle \"4\"\r\nSET chatStyle \"im\"\r\nSET seenX \"1\"\r\n",
    );
    fx.v.account("100#2").write(
        "config-cache.wtf",
        b"SET cameraSmoothStyle \"0\"\nSET mine \"1\"\n",
    );
    fx.v.account("100#1")
        .write("bindings-cache.wtf", b"changed binds\n");
    (
        fx,
        Request::new(RequestKind::Update)
            .with_share(binds_only())
            .with_settings(linkstone_engine::SettingGroups {
                camera: true,
                chat_options: true,
                ..Default::default()
            }),
    )
}

fn change_main_accounts(v: &linkstone_testkit::Version) -> Vec<OsString> {
    let m = v.add_account("100#1");
    v.shared_account("100#2", &m);
    v.shared_account("100#3", &m);
    v.add_account("100#4");
    names(&["100#1", "100#2", "100#3", "100#4"])
}

fn sc_change_main_current() -> (Fx, Request) {
    let fx = Fx::new(change_main_accounts);
    let nm = fx.acct(1);
    (fx, Request::new(RequestKind::ChangeMain { new_main: nm }))
}

fn sc_change_main_own() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.add_account("100#2");
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    let nm = fx.acct(1);
    let req = Request::new(RequestKind::ChangeMain { new_main: nm }).with_answers(Answers {
        winner: Some(Winner::NewMainsOwn),
        ..Answers::default()
    });
    (fx, req)
}

fn sc_change_main_shared_wins() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.add_account("100#2");
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    let nm = fx.acct(1);
    let req = Request::new(RequestKind::ChangeMain { new_main: nm }).with_answers(Answers {
        winner: Some(Winner::Current),
        ..Answers::default()
    });
    (fx, req)
}

fn sc_unlink_all() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        v.shared_account("100#2", &m);
        v.shared_account("100#3", &m);
        names(&["100#1", "100#2", "100#3"])
    });
    (fx, Request::new(RequestKind::UnlinkAll))
}

fn sc_take_over() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.outside_shared_account("100#2");
        v.broken_link_account("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    (
        fx,
        Request::new(RequestKind::TakeOver).with_share(ShareSet {
            keybinds: false,
            macros: false,
            hud_layout: false,
            ..ShareSet::default()
        }),
    )
}

fn sc_bring_back() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        v.add_account("100#1");
        v.add_account("100#2");
        v.add_account_without_settings("100#3");
        names(&["100#1", "100#2", "100#3"])
    });
    inner_link(&fx, 1);
    let r = linked(&fx);
    (fx, Request::new(RequestKind::BringBack { from: r.op }))
}

/// The reviewer's X10: a chain (100#3 -> 100#2 -> main) and a main change to its middle.
fn sc_change_main_chain() -> (Fx, Request) {
    let fx = Fx::new(|v| {
        let m = v.add_account("100#1");
        let b = v.shared_account("100#2", &m);
        let c = v.add_account_without_settings("100#3");
        linkstone_testkit::tree::junction(v.guard(), &c.settings(), &b.settings());
        names(&["100#1", "100#2", "100#3"])
    });
    let nm = fx.acct(1);
    (fx, Request::new(RequestKind::ChangeMain { new_main: nm }))
}

const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "change main, chain",
        build: sc_change_main_chain,
        all_or_nothing: true,
    },
    Scenario {
        name: "link",
        build: sc_link,
        all_or_nothing: false,
    },
    Scenario {
        name: "fix",
        build: sc_fix,
        all_or_nothing: false,
    },
    Scenario {
        name: "update",
        build: sc_update,
        all_or_nothing: false,
    },
    Scenario {
        name: "update, settings",
        build: sc_update_settings,
        all_or_nothing: false,
    },
    Scenario {
        name: "change main",
        build: sc_change_main_current,
        all_or_nothing: true,
    },
    Scenario {
        name: "change main, new main's own win",
        build: sc_change_main_own,
        all_or_nothing: true,
    },
    Scenario {
        name: "change main, shared win",
        build: sc_change_main_shared_wins,
        all_or_nothing: true,
    },
    Scenario {
        name: "unlink all",
        build: sc_unlink_all,
        all_or_nothing: false,
    },
    Scenario {
        name: "take over",
        build: sc_take_over,
        all_or_nothing: false,
    },
    Scenario {
        name: "bring back",
        build: sc_bring_back,
        all_or_nothing: false,
    },
];

fn scenario(name: &str) -> &'static Scenario {
    SCENARIOS.iter().find(|s| s.name == name).unwrap()
}

macro_rules! suite {
    ($crash:ident, $nested:ident, $fail:ident, $name:expr) => {
        #[test]
        fn $crash() {
            let n = crash_every_call(scenario($name));
            eprintln!("crash points for {}: {} calls x 2 forms", $name, n);
        }
        #[test]
        fn $nested() {
            let (n, total) = crash_during_recovery(scenario($name));
            eprintln!(
                "recovery crash points for {}: {total} (exec calls {n})",
                $name
            );
        }
        #[test]
        fn $fail() {
            fail_every_call(scenario($name));
        }
    };
}

suite!(crash_link, crash_in_recovery_link, fail_link, "link");
suite!(crash_fix, crash_in_recovery_fix, fail_fix, "fix");
suite!(
    crash_update,
    crash_in_recovery_update,
    fail_update,
    "update"
);
suite!(
    crash_update_settings,
    crash_in_recovery_update_settings,
    fail_update_settings,
    "update, settings"
);
suite!(
    crash_change_main,
    crash_in_recovery_change_main,
    fail_change_main,
    "change main"
);
suite!(
    crash_change_main_own,
    crash_in_recovery_change_main_own,
    fail_change_main_own,
    "change main, new main's own win"
);
suite!(
    crash_change_main_shared,
    crash_in_recovery_change_main_shared,
    fail_change_main_shared,
    "change main, shared win"
);
suite!(
    crash_unlink_all,
    crash_in_recovery_unlink_all,
    fail_unlink_all,
    "unlink all"
);
suite!(
    crash_take_over,
    crash_in_recovery_take_over,
    fail_take_over,
    "take over"
);
suite!(
    crash_bring_back,
    crash_in_recovery_bring_back,
    fail_bring_back,
    "bring back"
);
suite!(
    crash_change_main_chain,
    crash_in_recovery_change_main_chain,
    fail_change_main_chain,
    "change main, chain"
);

// ---------------------------------------------------------------------------------------
// Unix: the same runs on a volume without an exclusive rename. Every move takes the
// core's fallback (hard link and unlink for files and links, check then rename for
// folders); every crash and failure point must still leave each account whole.

#[cfg(unix)]
fn sc_link_no_exclusive_rename() -> (Fx, Request) {
    let fx = Fx::new_on(
        link_accounts,
        linkstone_testkit::FaultyPlatform::native_without_exclusive_rename(),
    );
    inner_link(&fx, 1);
    (fx, Request::new(RequestKind::Link).with_share(binds_only()))
}

#[cfg(unix)]
fn sc_change_main_no_exclusive_rename() -> (Fx, Request) {
    let fx = Fx::new_on(
        change_main_accounts,
        linkstone_testkit::FaultyPlatform::native_without_exclusive_rename(),
    );
    let nm = fx.acct(1);
    (fx, Request::new(RequestKind::ChangeMain { new_main: nm }))
}

#[cfg(unix)]
const NO_EXCLUSIVE_RENAME: &[Scenario] = &[
    Scenario {
        name: "link, no exclusive rename",
        build: sc_link_no_exclusive_rename,
        all_or_nothing: false,
    },
    Scenario {
        name: "change main, no exclusive rename",
        build: sc_change_main_no_exclusive_rename,
        all_or_nothing: true,
    },
];

#[cfg(unix)]
#[test]
fn crash_and_fail_every_call_without_exclusive_rename() {
    for s in NO_EXCLUSIVE_RENAME {
        let n = crash_every_call(s);
        eprintln!("crash points for {}: {n} calls x 2 forms", s.name);
        fail_every_call(s);
    }
}

#[cfg(unix)]
#[test]
fn crash_in_recovery_without_exclusive_rename() {
    for s in NO_EXCLUSIVE_RENAME {
        let (n, total) = crash_during_recovery(s);
        eprintln!(
            "recovery crash points for {}: {total} (exec calls {n})",
            s.name
        );
    }
}
