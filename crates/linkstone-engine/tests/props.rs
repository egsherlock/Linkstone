//! Property test (ARCHITECTURE 7.2): random mixes of fixture accounts, random request
//! sequences, an optional crash at a random call of one request, recovery after it.
//! Invariants after every request: no file content lost, no Linkstone temp names left,
//! the main's settings (wherever the main now is) hold exactly what they held at the
//! start, nothing unfinished in the journal, and recovery a second time changes nothing.
#![cfg(windows)]

mod common;

use common::*;
use linkstone_core::model::OpId;
use linkstone_engine::{Answers, NullSink, Request, RequestKind, Winner, exec, plan};
use linkstone_testkit::{Fault, Snapshot, catch_crash};
use proptest::prelude::*;

#[derive(Debug, Clone, Copy)]
enum K {
    Real,
    NoSettings,
    Empty,
    Shared,
    OldTool,
    Broken,
    Outside,
    Stray,
    SelfLink,
    ReadOnlyShared,
}

#[derive(Debug, Clone, Copy)]
enum Op {
    Link,
    Fix,
    Update,
    UnlinkAll,
    TakeOver,
    BringBackLast,
    ChangeMain(usize),
    TouchMain,
}

fn kind() -> impl Strategy<Value = K> {
    prop_oneof![
        Just(K::Real),
        Just(K::NoSettings),
        Just(K::Empty),
        Just(K::Shared),
        Just(K::OldTool),
        Just(K::Broken),
        Just(K::Outside),
        Just(K::Stray),
        Just(K::SelfLink),
        Just(K::ReadOnlyShared),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => Just(Op::Link),
        1 => Just(Op::Fix),
        1 => Just(Op::Update),
        1 => Just(Op::UnlinkAll),
        1 => Just(Op::TakeOver),
        2 => Just(Op::BringBackLast),
        1 => (1usize..5).prop_map(Op::ChangeMain),
        1 => Just(Op::TouchMain),
    ]
}

fn build(kinds: &[K]) -> Fx {
    let kinds = kinds.to_vec();
    Fx::new(move |v| {
        let m = v.add_account("100#1");
        let mut n = vec![os("100#1")];
        for (i, k) in kinds.iter().enumerate() {
            let name = format!("100#{}", i + 2);
            match k {
                K::Real => {
                    v.add_account(&name);
                }
                K::NoSettings => {
                    v.add_account_without_settings(&name);
                }
                K::Empty => {
                    v.empty_settings_account(&name);
                }
                K::Shared => {
                    v.shared_account(&name, &m);
                }
                K::OldTool => {
                    v.old_tool_shared_account(&name, &m, "20240101");
                }
                K::Broken => {
                    v.broken_link_account(&name);
                }
                K::Outside => {
                    v.outside_shared_account(&name);
                }
                K::Stray => {
                    v.stray_file_account(&name);
                }
                K::SelfLink => {
                    v.self_link_account(&name);
                }
                K::ReadOnlyShared => {
                    v.read_only_shared_account(&name, &m);
                }
            }
            n.push(os(&name));
        }
        n
    })
}

fn run(kinds: Vec<K>, ops: Vec<Op>, crash: Option<(usize, usize, bool)>) {
    let mut fx = build(&kinds);
    let mut before_all = fx.snap();
    let main_content = Snapshot::take(&fx.p(0)).contents();
    let mut main = 0usize;
    let mut last: Option<OpId> = None;
    for (step, o) in ops.iter().enumerate() {
        let kind = match o {
            Op::Link => RequestKind::Link,
            Op::Fix => RequestKind::Fix,
            Op::Update => RequestKind::Update,
            Op::UnlinkAll => RequestKind::UnlinkAll,
            Op::TakeOver => RequestKind::TakeOver,
            Op::BringBackLast => match last {
                Some(op) => RequestKind::BringBack { from: op },
                None => continue,
            },
            Op::ChangeMain(i) => {
                let i = i % fx.input.accounts.len();
                if i == main {
                    continue;
                }
                RequestKind::ChangeMain {
                    new_main: fx.acct(i),
                }
            }
            Op::TouchMain => {
                let m = fx.v.account(fx.folder(main));
                m.write("bindings-cache.wtf", format!("binds {step}\n").as_bytes());
                // The player's own change: the new baseline for "nothing lost".
                before_all = fx.snap();
                continue;
            }
        };
        let req = Request::new(kind.clone()).with_answers(Answers {
            winner: Some(Winner::Current),
            accept_partial: true,
            ..Answers::default()
        });
        let p = plan(&fx.platform, &fx.input, &req, fx.game.as_ref()).unwrap();
        if !p.can_apply() {
            continue;
        }
        fx.faulty.reset();
        let crash_here = crash.filter(|(at, _, _)| *at == step);
        if let Some((_, k, after)) = crash_here {
            fx.faulty.inject_at(
                k,
                if after {
                    Fault::CrashAfter
                } else {
                    Fault::Crash
                },
            );
        }
        let out = catch_crash(|| {
            exec(
                &fx.platform,
                &fx.input,
                &p,
                fx.game.as_ref(),
                &NullSink,
                &fast(),
            )
        });
        fx.faulty.reset();
        let what = format!("{kinds:?} {ops:?} {crash:?} at {step}");
        match out {
            Ok(r) => {
                let r = r.unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(r.needs_attention.is_empty(), "{what}: {r:?}");
                if !r.done.is_empty() {
                    last = Some(r.op);
                }
                if let (Some(nm), RequestKind::ChangeMain { .. }) = (&r.new_main, &kind) {
                    main = fx.input.accounts.iter().position(|a| &a.id == nm).unwrap();
                    fx.input.main = Some(nm.clone());
                }
            }
            Err(_) => {
                let rep = fx.recover();
                assert!(rep.look_only.is_none(), "{what}: {rep:?}");
                // A main change that was finished by recovery moved the main.
                if let RequestKind::ChangeMain { new_main } = &kind {
                    let i = fx
                        .input
                        .accounts
                        .iter()
                        .position(|a| &a.id == new_main)
                        .unwrap();
                    if fx.is_real(i) && !fx.is_real(main) {
                        main = i;
                        fx.input.main = Some(new_main.clone());
                    }
                }
            }
        }
        let rep = fx.recover();
        assert!(
            rep.look_only.is_none() && rep.ops.is_empty(),
            "{what}: {rep:?}"
        );
        linkstone_testkit::assert_nothing_lost(&before_all, &fx.snap());
        no_leftovers(&fx.snap_accounts()).unwrap_or_else(|e| panic!("{what}: {e}"));
        let now = Snapshot::take(&fx.p(main)).contents();
        assert_eq!(now, main_content, "{what}: the main's settings changed");
        assert_eq!(fx.journal_unfinished(), 0, "{what}");
        let snap = fx.snap();
        let again = fx.recover();
        assert!(again.ops.is_empty() && again.swept == 0, "{what}");
        linkstone_testkit::assert_same(&snap, &fx.snap());
    }
}

/// 12 cases by default, 64 with `LINKSTONE_EXHAUSTIVE=1`.
fn cases() -> u32 {
    if std::env::var_os("LINKSTONE_EXHAUSTIVE").is_some_and(|v| v != "0") {
        64
    } else {
        12
    }
}

proptest! {
#![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]
    #[test]
    fn random_setups_and_sequences(
        kinds in prop::collection::vec(kind(), 1..5),
        ops in prop::collection::vec(op(), 1..6),
        crash in prop::option::of((0usize..6, 1usize..80, any::<bool>())),
    ) {
        run(kinds, ops, crash);
    }
}
