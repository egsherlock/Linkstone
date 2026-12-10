//! End to end through the command handlers, with the `changes` feature, on fake installs
//! built by `linkstone-testkit` in temp folders: every request kind, waiting for the game,
//! cancelling, stale plans, a crash and the recovery at the next start, `busy`, read-only
//! files and a look-only version. After every step both the disk (nothing lost, the main
//! untouched) and what `version_detail` then reports are checked.
//!
//! Every case runs on Windows and macOS (and builds on Linux): links are made the way each
//! OS makes them (junctions on Windows, symlinks on Unix) by `linkstone-testkit`, and
//! read-only files through its portable helper. No case here needs Windows; one that did
//! would be gated on its own, with why.
#![cfg(feature = "changes")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use linkstone_app::core::{AppCore, BringBackAnswers, CoreConfig};
use linkstone_app::wire::{
    ApplyResult, BuildPlanRequest, ErrorCode, LinkSet, Plan, PlanKind, ProgressEvent, Winner,
};
use linkstone_app::wire::{PartialCounts, ReadOnlyFile};
use linkstone_core::platform::{
    LinkOps, Native, Node, Platform, PlatformError, ProcessProbe, RunningProcess,
};
use linkstone_scan::checks::{FixedSession, Session};
use linkstone_testkit::portable::set_read_only;
use linkstone_testkit::{
    FakeInstall, Fault, FaultyPlatform, Snapshot, Version, assert_nothing_lost, assert_same,
    catch_crash, ops,
};
use serde_json::{Value, json};

const LOGIN: &str = "123456789";

/// A bring back with no question answered.
const NO: BringBackAnswers = BringBackAnswers {
    accept_partial: Vec::new(),
    accept_changed_links: Vec::new(),
};

/// The counts of the `backupPartial` question a preview shows.
fn shown_partial(pv: &Value) -> PartialCounts {
    let q = pv["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["kind"] == "backupPartial")
        .unwrap_or_else(|| panic!("no backupPartial in {pv}"));
    PartialCounts {
        have: q["have"].as_u64().unwrap(),
        total: q["total"].as_u64().unwrap(),
    }
}

fn changed_links_for(accounts: &[u32]) -> BringBackAnswers {
    BringBackAnswers {
        accept_partial: Vec::new(),
        accept_changed_links: accounts.iter().map(|n| acc(*n)).collect(),
    }
}

fn acc(n: u32) -> String {
    format!("{LOGIN}#{n}")
}

// ---------------------------------------------------------------------------------------
// The game, as the process list shows it

/// Reports the version's `Wow.exe` as running while `running` is set.
struct Game {
    running: AtomicBool,
    exe: PathBuf,
}

impl ProcessProbe for Game {
    fn running_processes(&self) -> Result<Vec<RunningProcess>, PlatformError> {
        Ok(if self.running.load(Ordering::SeqCst) {
            vec![RunningProcess {
                name: "Wow.exe".into(),
                exe: Some(self.exe.clone()),
                ..RunningProcess::default()
            }]
        } else {
            Vec::new()
        })
    }
}

// ---------------------------------------------------------------------------------------
// Fixture

struct Fx {
    install: FakeInstall,
    v: Version,
    app_dir: tempfile::TempDir,
    game: Arc<Game>,
    faulty: Option<Arc<FaultyPlatform>>,
}

impl Fx {
    fn new(setup: impl FnOnce(&Version)) -> Fx {
        Self::build(setup, false)
    }

    fn build(setup: impl FnOnce(&Version), faulty: bool) -> Fx {
        let install = FakeInstall::new();
        std::fs::write(
            install.root().join(".build.info"),
            "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\neu|1|0123|4567|12.1.7.71319|wow\n",
        )
        .unwrap();
        let v = install.version("_retail_", "wow", "Wow.exe");
        setup(&v);
        let game = Arc::new(Game {
            running: AtomicBool::new(false),
            exe: v.path().join("Wow.exe"),
        });
        let faulty = faulty.then(|| {
            let f = Arc::new(FaultyPlatform::native());
            f.count_only(ops::MUTATING);
            f
        });
        Fx {
            install,
            v,
            app_dir: tempfile::tempdir().unwrap(),
            game,
            faulty,
        }
    }

    /// Retail: WoW1 (the main to be, with characters and its own keybinds), WoW2, WoW3.
    fn retail() -> Fx {
        Fx::new(|v| {
            let one = v.add_account(acc(1));
            one.add_character("Silvermoon", "Thunderhoof");
            one.add_character("Kazzak", "Mistweave");
            let two = v.add_account(acc(2));
            two.add_character("Silvermoon", "Embervale");
            v.add_account(acc(3));
        })
    }

    fn platform(&self) -> Platform {
        let mut p = match &self.faulty {
            Some(f) => {
                let mut p = f.platform();
                p.clock = Arc::new(linkstone_core::platform::SystemClock);
                p
            }
            None => Platform::native(self.game.clone()),
        };
        p.processes = self.game.clone();
        p
    }

    /// A fresh start of the app: recovery runs first, as the interface does.
    fn start(&self) -> AppCore {
        let core = self.open();
        let _ = core.recover_pending();
        core
    }

    /// The app opened, before start-up recovery has run.
    fn open(&self) -> AppCore {
        let core = AppCore::new(CoreConfig {
            app_dir: self.app_dir.path().join("io.example.linkstone"),
            product_dbs: Vec::new(),
            platform: self.platform(),
            session: Arc::new(FixedSession(Session::normal())),
            sync_roots: Vec::new(),
            user_profile: None,
            documents: None,
            app_version: "0.1.0-test".into(),
            webview_version: None,
            run_from_zip: false,
            game_wait: Duration::from_millis(5),
        });
        let _ = core.add_picked_folder(self.install.root());
        core
    }

    fn id(&self, core: &AppCore) -> String {
        core.scan(false).versions[0].id.0.clone()
    }

    /// The install, without Linkstone's own journal and lock (appended to and held as
    /// they should be: they are not game content).
    fn snap(&self) -> Snapshot {
        let mut s = Snapshot::take(self.install.root());
        s.entries.retain(|p, _| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !(p.components().any(|c| c.as_os_str() == "Linkstone")
                && (name == "journal.jsonl" || name == "lock"))
        });
        s
    }

    fn account_dir(&self, n: u32) -> PathBuf {
        self.v.accounts_dir().join(acc(n))
    }

    fn p(&self, n: u32) -> PathBuf {
        self.account_dir(n).join("SavedVariables")
    }

    fn main_snap(&self, n: u32) -> Snapshot {
        Snapshot::take(&self.account_dir(n))
    }

    /// P of account `n` is a link that resolves to account `m`'s P.
    fn linked_to(&self, n: u32, m: u32) -> bool {
        let native = Native::default();
        matches!(native.inspect(&self.p(n)), Ok(Node::DirLink(_)))
            && std::fs::canonicalize(self.p(n)).ok() == std::fs::canonicalize(self.p(m)).ok()
    }

    fn is_real(&self, n: u32) -> bool {
        matches!(
            Native::default().inspect(&self.p(n)),
            Ok(Node::Directory { .. })
        )
    }

    /// Removes the link at account `n`'s P through its own handle and leaves an empty
    /// folder, as a game update does.
    fn game_update_empties(&self, n: u32) {
        let native = Native::default();
        let p = self.p(n);
        let Node::DirLink(l) = native.inspect(&p).unwrap() else {
            panic!("not a link")
        };
        native.remove_dir_link(&p, &l.stored_target).unwrap();
        linkstone_testkit::tree::mkdir(self.install.guard(), &p);
    }
}

// ---------------------------------------------------------------------------------------
// Reading results

/// As the interface receives it; every key is checked to be camelCase on the way (no
/// field of any result in these tests goes out in snake case).
fn to_json<T: serde::Serialize>(v: &T) -> Value {
    let j = serde_json::to_value(v).unwrap();
    assert_camel_case(&j, &j);
    j
}

fn assert_camel_case(v: &Value, whole: &Value) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                assert!(!k.contains('_'), "snake_case key {k:?} in {whole}");
                assert_camel_case(x, whole);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| assert_camel_case(x, whole)),
        _ => {}
    }
}

fn detail(core: &AppCore, id: &str) -> Value {
    to_json(&core.version_detail(id).unwrap())
}

/// The interface's status rule (src/logic/status.ts), by licence name.
fn statuses(d: &Value) -> Vec<(String, &'static str)> {
    let look_only = d["card"]["kind"] == "lookOnly";
    let has_main = !d["main"].is_null();
    d["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let c = |k: &str| a["conditions"].as_array().unwrap().contains(&json!(k));
            let new = a["isNew"] == true;
            let s = if look_only {
                "notChecked"
            } else if a["isMain"] == true {
                "main"
            } else if !has_main {
                "notLinked"
            } else if c("broken") {
                "needsFixing"
            } else if a["include"] == false || c("notLinked") {
                if new { "newNotLinked" } else { "notLinked" }
            } else if c("changed") {
                "needsUpdate"
            } else {
                "linked"
            };
            (a["licenceName"].as_str().unwrap().to_string(), s)
        })
        .collect()
}

fn st(d: &Value) -> Vec<&'static str> {
    statuses(d).into_iter().map(|(_, s)| s).collect()
}

fn row(d: &Value, n: u32) -> &Value {
    d["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == json!(acc(n)))
        .unwrap()
}

fn link_req(id: &str, include: &[u32], main: Option<u32>) -> BuildPlanRequest {
    BuildPlanRequest {
        version_id: id.to_string(),
        kind: PlanKind::Link,
        include: include.iter().map(|n| acc(*n)).collect(),
        link: LinkSet::default(),
        main: main.map(acc),
        new_main: None,
        winner: None,
        replace_read_only: None,
        take_over: None,
        copy_reset_main: None,
        replace_shared: None,
    }
}

fn req(id: &str, kind: PlanKind) -> BuildPlanRequest {
    BuildPlanRequest {
        kind,
        ..link_req(id, &[], None)
    }
}

/// Collects progress events.
#[derive(Default)]
struct Events(Mutex<Vec<ProgressEvent>>);

impl Events {
    fn push(&self, e: ProgressEvent) {
        self.0.lock().unwrap().push(e);
    }
    fn kinds(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|e| to_json(e)["kind"].as_str().unwrap().to_string())
            .collect()
    }
    fn has(&self, kind: &str) -> bool {
        self.kinds().iter().any(|k| k == kind)
    }
}

fn apply(core: &AppCore, plan: &Plan) -> ApplyResult {
    let events = Events::default();
    let r = core.apply_plan(&plan.plan_id, &|e| events.push(e)).unwrap();
    // Every event is in the contract's shape.
    for e in events.0.lock().unwrap().iter() {
        let v = to_json(e);
        let k = v["kind"].as_str().unwrap();
        assert!(
            [
                "started",
                "accountStep",
                "accountDone",
                "accountFailed",
                "blockedByGame",
                "blockedByBattleNet",
                "unblocked",
                "finished"
            ]
            .contains(&k),
            "{v}"
        );
    }
    r
}

/// Plan and run, expecting success for `n` accounts.
fn run(core: &AppCore, r: BuildPlanRequest, n: u32) -> ApplyResult {
    let plan = core.build_plan(r).unwrap();
    assert!(plan.blockers.is_empty(), "{plan:?}");
    let res = apply(core, &plan);
    assert!(res.refused.is_none(), "{res:?}");
    assert_eq!(res.done, n, "{res:?}");
    assert!(res.failed.is_empty(), "{res:?}");
    res
}

fn first_run(fx: &Fx, core: &AppCore, id: &str) -> ApplyResult {
    let p = to_json(&core.propose_main(id).unwrap());
    assert_eq!(p["accountId"], json!(acc(1)));
    let _ = fx;
    run(core, link_req(id, &[2, 3], Some(1)), 2)
}

// ---------------------------------------------------------------------------------------
// Scenarios

#[test]
fn first_run_then_bring_back() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let before = fx.snap();
    let main_before = fx.main_snap(1);
    let two_before = Snapshot::take(&fx.account_dir(2));
    assert_eq!(st(&detail(&core, &id)), ["notLinked"; 3]);

    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert_eq!(plan.link_count, 2);
    assert_eq!(plan.accounts.len(), 2);
    let two = to_json(&plan.accounts[0]);
    assert_eq!(two["accountId"], json!(acc(2)));
    assert!(
        two["loses"]
            .as_array()
            .unwrap()
            .contains(&json!("addonSettings")),
        "{two}"
    );
    assert!(
        two["loses"]
            .as_array()
            .unwrap()
            .contains(&json!("keybinds")),
        "{two}"
    );
    // Planning changes nothing.
    assert_same(&before, &fx.snap());

    let events = Events::default();
    let r = core.apply_plan(&plan.plan_id, &|e| events.push(e)).unwrap();
    assert_eq!(r.done, 2, "{r:?}");
    let k = events.kinds();
    assert_eq!(k.first().map(String::as_str), Some("started"));
    assert_eq!(k.last().map(String::as_str), Some("finished"));
    assert_eq!(k.iter().filter(|x| *x == "accountDone").count(), 2);
    assert!(fx.linked_to(2, 1) && fx.linked_to(3, 1));
    assert_same(&main_before, &fx.main_snap(1));
    assert_nothing_lost(&before, &fx.snap());

    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"), "{d}");
    assert_eq!(d["main"], json!(acc(1)));
    assert_eq!(d["version"]["firstRunState"], json!("linked"));
    let h = to_json(&core.history(Some(&id)).unwrap());
    let entries = h["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{h}");
    assert_eq!(entries[0]["kind"], json!("link"));
    assert_eq!(entries[0]["undoable"], json!(true));
    assert_eq!(entries[0]["accountIds"], json!([acc(2), acc(3)]));
    assert_eq!(entries[0]["backup"], json!({"kind": "ok"}));
    let things = entries[0]["things"].as_array().unwrap();
    assert!(
        things.contains(&json!("addonSettings")) && things.contains(&json!("keybinds")),
        "{h}"
    );
    assert_eq!(
        Some(r.history_id.clone().unwrap()),
        entries[0]["id"].as_str().map(str::to_string)
    );
    assert!(
        core.restore_point_folder(r.history_id.as_deref().unwrap())
            .unwrap()
            .is_dir()
    );

    // Bring back.
    let hid = r.history_id.unwrap();
    let pv = to_json(&core.preview_undo(&hid, None, &NO).unwrap());
    assert_eq!(pv["comesBack"], json!([acc(2), acc(3)]), "{pv}");
    assert_eq!(pv["perAccountNow"][0]["now"], json!("linkedToMain"));
    assert_eq!(pv["alsoUndoesNewer"], json!(false));
    let mid = fx.snap();
    let u = core.undo(&hid, &NO, None, &|_| {}).unwrap();
    assert_eq!(u.done, 2, "{u:?}");
    assert!(fx.is_real(2) && fx.is_real(3));
    assert_nothing_lost(&mid, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));
    // WoW2's own settings and keybinds are back exactly.
    assert_same(&two_before, &Snapshot::take(&fx.account_dir(2)));
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "notLinked", "notLinked"], "{d}");
    let h = to_json(&core.history(Some(&id)).unwrap());
    let e = h["entries"].as_array().unwrap();
    assert_eq!(e.len(), 2, "{h}");
    assert_eq!(e[0]["kind"], json!("bringBack"));
    assert_eq!(e[0]["undid"], json!(hid));
    assert_eq!(e[1]["undoneBy"], e[0]["id"]);
    // `undoable` is exactly the engine's answer; it never contradicts `notUndoable`.
    assert_eq!(
        e[1]["undoable"] == json!(false),
        e[1].get("notUndoable").is_some(),
        "{h}"
    );
}

#[test]
fn a_game_update_that_left_an_empty_folder_is_fixed() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    fx.game_update_empties(2);
    let _ = core.scan(true);
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "needsFixing", "linked"], "{d}");
    assert_eq!(row(&d, 2)["reason"], json!("gameUpdateUnlinked"));
    assert_eq!(d["card"]["kind"], json!("patchUnlinked"), "{d}");
    let before = fx.snap();
    let main_before = fx.main_snap(1);
    let plan = core.build_plan(req(&id, PlanKind::Repair)).unwrap();
    assert_eq!(plan.accounts.len(), 1, "{plan:?}");
    assert_eq!(plan.accounts[0].account_id, acc(2));
    let r = apply(&core, &plan);
    assert_eq!(r.done, 1, "{r:?}");
    assert!(fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"));
}

#[test]
fn the_mains_keybinds_changed_and_are_updated() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    let binds = fx.account_dir(1).join("bindings-cache.wtf");
    // The game rewrites the file with the same bytes at logout: not a change.
    let same = std::fs::read(&binds).unwrap();
    std::fs::write(&binds, &same).unwrap();
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
    // A real change.
    std::fs::write(&binds, b"bind 1 NEW\n").unwrap();
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "needsUpdate", "needsUpdate"], "{d}");
    assert_eq!(d["card"]["kind"], json!("mainChanged"));
    assert_eq!(d["card"]["things"], json!(["keybinds"]));
    let before = fx.snap();
    let main_before = fx.main_snap(1);
    let r = run(&core, req(&id, PlanKind::Update), 2);
    assert!(r.history_id.is_some());
    assert_eq!(
        std::fs::read(fx.account_dir(2).join("bindings-cache.wtf")).unwrap(),
        b"bind 1 NEW\n"
    );
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"));
}

#[test]
fn a_new_licence_appears_and_is_linked() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    let four = fx.v.add_account(acc(4));
    four.add_character("Silvermoon", "Newcomer");
    let _ = core.scan(true);
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "linked", "newNotLinked"], "{d}");
    assert_eq!(
        d["card"],
        json!({"kind": "newAccount", "accountId": acc(4)})
    );
    let before = fx.snap();
    run(&core, link_req(&id, &[2, 3, 4], None), 1);
    assert!(fx.linked_to(4, 1));
    assert_nothing_lost(&before, &fx.snap());
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "linked", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"));
}

#[test]
fn change_main_when_everyone_is_linked() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    let before = fx.snap();
    let mut r = req(&id, PlanKind::ChangeMain);
    r.new_main = Some(acc(2));
    r.winner = Some(Winner::Current);
    let plan = core.build_plan(r).unwrap();
    assert_eq!(plan.new_main.as_deref(), Some(acc(2).as_str()));
    assert!(plan.questions.is_empty(), "{plan:?}");
    let res = apply(&core, &plan);
    assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    assert_nothing_lost(&before, &fx.snap());
    assert!(fx.is_real(2) && fx.linked_to(1, 2) && fx.linked_to(3, 2));
    let d = detail(&core, &id);
    assert_eq!(d["main"], json!(acc(2)));
    assert_eq!(st(&d), ["linked", "main", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"), "{d}");
    let h = to_json(&core.history(Some(&id)).unwrap());
    assert_eq!(h["entries"][0]["kind"], json!("changeMain"));
    assert_eq!(h["entries"][0]["newMain"], json!(acc(2)));
}

fn change_main_to_an_unlinked_account(winner: Winner) -> (Fx, AppCore, String) {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    // WoW3 stays out, with its own addon settings.
    run(&core, link_req(&id, &[2], Some(1)), 1);
    let mut r = req(&id, PlanKind::ChangeMain);
    r.new_main = Some(acc(3));
    let asked = core.build_plan(r.clone()).unwrap();
    assert!(
        to_json(&asked.questions)
            .to_string()
            .contains("whichSettingsWin"),
        "{asked:?}"
    );
    let before = fx.snap();
    r.winner = Some(winner);
    let plan = core.build_plan(r).unwrap();
    assert!(plan.questions.is_empty(), "{plan:?}");
    let res = apply(&core, &plan);
    assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    assert_nothing_lost(&before, &fx.snap());
    assert!(fx.is_real(3) && fx.linked_to(1, 3) && fx.linked_to(2, 3));
    let d = detail(&core, &id);
    assert_eq!(d["main"], json!(acc(3)));
    // WoW2's keybinds were copied from WoW1; the new main has its own, so WoW2 needs
    // an update (a main change copies nothing, MC-06). WoW1 never had a copy.
    assert_eq!(st(&d), ["linked", "needsUpdate", "main"], "{d}");
    assert_eq!(d["card"]["kind"], json!("mainChanged"), "{d}");
    run(&core, req(&id, PlanKind::Update), 2);
    assert_eq!(
        std::fs::read(fx.account_dir(2).join("bindings-cache.wtf")).unwrap(),
        std::fs::read(fx.account_dir(3).join("bindings-cache.wtf")).unwrap()
    );
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["linked", "linked", "main"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"), "{d}");
    (fx, core, id)
}

#[test]
fn change_main_keeping_the_settings_everyone_uses() {
    let (fx, _core, _id) = change_main_to_an_unlinked_account(Winner::Current);
    // Everyone now uses what WoW1 had: the shared settings moved under WoW3.
    let lua = std::fs::read_to_string(fx.p(3).join("WeakAuras.lua")).unwrap();
    assert!(lua.contains(&acc(1)), "{lua}");
}

#[test]
fn change_main_to_the_new_mains_own_settings() {
    let (fx, _core, _id) = change_main_to_an_unlinked_account(Winner::NewMainsOwn);
    let lua = std::fs::read_to_string(fx.p(3).join("WeakAuras.lua")).unwrap();
    assert!(lua.contains(&acc(3)), "{lua}");
}

#[test]
fn unlink_all_then_link_again() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    let before = fx.snap();
    let main_before = fx.main_snap(1);
    run(&core, req(&id, PlanKind::UnlinkAll), 2);
    assert!(fx.is_real(2) && fx.is_real(3));
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "notLinked", "notLinked"], "{d}");
    // Nothing but the main is linked: the "nothing linked yet" card, never `linked`.
    assert_eq!(d["card"], json!({"kind": "notLinked", "count": 2}), "{d}");
    let before = fx.snap();
    run(&core, link_req(&id, &[2, 3], None), 2);
    assert!(fx.linked_to(2, 1) && fx.linked_to(3, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
}

#[test]
fn take_over_an_account_another_tool_pointed_elsewhere() {
    let mut outside = PathBuf::new();
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        let (two, store) = v.outside_shared_account(acc(2));
        two.add_character("Silvermoon", "Embervale");
        outside = store;
    });
    let outside_before = Snapshot::take(&outside);
    let core = fx.start();
    let id = fx.id(&core);
    core.set_main(&id, &acc(1), false).unwrap();
    let d = detail(&core, &id);
    assert_eq!(d["card"]["question"], json!("outsideFolder"), "{d}");
    let before = fx.snap();
    let mut r = link_req(&id, &[2], None);
    r.take_over = Some(vec![acc(2)]);
    let plan = core.build_plan(r).unwrap();
    assert!(
        to_json(&plan.accounts[0])["notes"]
            .to_string()
            .contains("takesOverOtherTool"),
        "{plan:?}"
    );
    let res = apply(&core, &plan);
    assert_eq!(res.done, 1, "{res:?}");
    assert!(fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
    // The other tool's folder outside the game is never touched.
    assert_same(&outside_before, &Snapshot::take(&outside));
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"));
}

#[test]
fn a_setup_another_tool_linked_correctly() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        let two = v.shared_account(acc(2), &one);
        two.add_character("Silvermoon", "Embervale");
    });
    let core = fx.start();
    let id = fx.id(&core);
    let d = detail(&core, &id);
    assert_eq!(d["showFoundLinkedNote"], json!(true), "{d}");
    assert_eq!(st(&d), ["main", "linked"], "{d}");
    // Nothing to do for addon settings: already linked, nothing replaced.
    let before = fx.snap();
    let only_addons = BuildPlanRequest {
        link: LinkSet {
            keybinds: false,
            macros: false,
            hud_layout: false,
            ..LinkSet::default()
        },
        ..link_req(&id, &[2], None)
    };
    let plan = core.build_plan(only_addons).unwrap();
    assert!(plan.accounts[0].already_linked, "{plan:?}");
    assert!(plan.accounts[0].loses.is_empty(), "{plan:?}");
    let r = apply(&core, &plan);
    assert!(r.refused.is_none(), "{r:?}");
    let accounts = Snapshot::take(&fx.v.accounts_dir());
    assert_same(
        &before.subtree(fx.v.accounts_dir().strip_prefix(fx.install.root()).unwrap()),
        &accounts,
    );
    assert_eq!(st(&detail(&core, &id)), ["main", "linked"]);
    // An update of the copies works.
    run(&core, req(&id, PlanKind::Update), 1);
    assert_eq!(
        std::fs::read(fx.account_dir(2).join("bindings-cache.wtf")).unwrap(),
        std::fs::read(fx.account_dir(1).join("bindings-cache.wtf")).unwrap()
    );
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked"], "{d}");
    assert_eq!(d["card"]["kind"], json!("linked"));
}

/// Waits until `cond` or a few seconds pass.
fn eventually(cond: impl Fn() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn the_game_open_at_start_blocks_then_the_run_waits_and_resumes() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    fx.game.running.store(true, Ordering::SeqCst);
    assert_eq!(
        to_json(&core.blockers(&id).unwrap()),
        json!([{"kind": "gameRunning"}])
    );
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert_eq!(to_json(&plan.blockers), json!([{"kind": "gameRunning"}]));
    let events = Events::default();
    let before = fx.snap();
    std::thread::scope(|s| {
        let h = s.spawn(|| core.apply_plan(&plan.plan_id, &|e| events.push(e)).unwrap());
        assert!(eventually(|| events.has("blockedByGame")));
        // Nothing changes while it waits.
        assert_same(&before, &fx.snap());
        // A second change meanwhile is refused as busy.
        let other = core.build_plan(req(&id, PlanKind::Repair));
        if let Ok(other) = other {
            let r = core.apply_plan(&other.plan_id, &|_| {}).unwrap();
            assert_eq!(r.refused.map(|e| e.code), Some(ErrorCode::Busy));
        }
        fx.game.running.store(false, Ordering::SeqCst);
        let r = h.join().unwrap();
        assert_eq!(r.done, 2, "{r:?}");
    });
    assert!(events.has("unblocked"));
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
}

#[test]
fn cancel_while_waiting_changes_nothing() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    fx.game.running.store(true, Ordering::SeqCst);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    let events = Events::default();
    let before = fx.snap();
    std::thread::scope(|s| {
        let h = s.spawn(|| core.apply_plan(&plan.plan_id, &|e| events.push(e)).unwrap());
        assert!(eventually(|| events.has("blockedByGame")));
        core.cancel_waiting(&plan.plan_id).unwrap();
        let r = h.join().unwrap();
        assert_eq!(r.cancelled, Some(true), "{r:?}");
        assert_eq!(r.done, 0);
    });
    fx.game.running.store(false, Ordering::SeqCst);
    assert_same(&before, &fx.snap());
    let d = detail(&core, &id);
    assert_eq!(
        d["main"],
        Value::Null,
        "the main is saved only by a run that changed something"
    );
}

#[test]
fn the_game_opening_mid_run_puts_that_account_back() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    let before = fx.snap();
    let fired = AtomicBool::new(false);
    let events = Events::default();
    let r = core
        .apply_plan(&plan.plan_id, &|e| {
            let v = to_json(&e);
            // The game starts while WoW2 is being linked, and closes again as soon as the
            // run starts waiting for it.
            if v["kind"] == "accountStep"
                && v["accountId"] == json!(acc(2))
                && v["step"] == "linking"
                && !fired.swap(true, Ordering::SeqCst)
            {
                fx.game.running.store(true, Ordering::SeqCst);
            }
            if v["kind"] == "blockedByGame" {
                fx.game.running.store(false, Ordering::SeqCst);
            }
            events.push(e);
        })
        .unwrap();
    assert_eq!(r.done, 1, "{r:?}");
    assert_eq!(r.failed.len(), 1, "{r:?}");
    assert_eq!(r.failed[0].account_id, acc(2));
    assert_eq!(r.failed[0].error.code, ErrorCode::GameRunning);
    assert!(fx.is_real(2) && fx.linked_to(3, 1));
    assert_nothing_lost(&before, &fx.snap());
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "notLinked", "linked"], "{d}");
    assert_eq!(d["card"], json!({"kind": "notLinked", "count": 1}), "{d}");
}

#[test]
fn a_stale_plan_is_refused_and_rebuilt() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    // WoW2 is played after the review: its addon settings change.
    std::fs::write(fx.p(2).join("NewAddon.lua"), b"-- new\n").unwrap();
    let before = fx.snap();
    let r = apply(&core, &plan);
    assert_eq!(
        r.refused.as_ref().map(|e| e.code),
        Some(ErrorCode::PlanChanged),
        "{r:?}"
    );
    assert_eq!(r.done, 0);
    // Refused before any account changed: nothing lost, every account as it was (the
    // engine may have prepared its own empty `Linkstone` folders).
    assert_nothing_lost(&before, &fx.snap());
    assert!(fx.is_real(2) && fx.is_real(3));
    // Nothing was prepared on disk for a plan that was refused.
    assert!(
        !fx.v
            .path()
            .join("Linkstone")
            .join("restore-points")
            .exists(),
        "a refused stale plan left Linkstone folders behind"
    );
    // The refusal carries the plan built again, under a new id; the old id is dead.
    let fresh = r
        .refused
        .as_ref()
        .unwrap()
        .plan
        .as_deref()
        .cloned()
        .expect("a new preview");
    assert_ne!(fresh.plan_id, plan.plan_id);
    let again = apply(&core, &plan);
    let e = again.refused.as_ref().expect("the old id is refused again");
    assert_eq!(e.code, ErrorCode::PlanChanged, "{e:?}");
    assert_eq!(
        e.plan.as_ref().map(|p| p.plan_id.clone()),
        Some(fresh.plan_id.clone())
    );
    assert_eq!(again.done, 0);
    assert_same(&before, &fx.snap());
    // An id never issued: refused the same way, with nothing to show.
    let r = core.apply_plan("plan-never-issued", &|_| {}).unwrap();
    let e = r.refused.expect("refused");
    assert_eq!((e.code, e.plan.is_none()), (ErrorCode::PlanChanged, true));
    // The new id, which the interface showed, runs.
    let run = apply(&core, &fresh);
    assert_eq!(run.done, 2, "{run:?}");
    assert!(fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_plan_id_is_bound_to_its_request_and_the_disk() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let a = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    // The same request on the same disk: the same plan.
    let same = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert_eq!(a.plan_id, same.plan_id);
    // Other accounts, switches or answers: other ids.
    let fewer = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
    let mut switches = link_req(&id, &[2, 3], Some(1));
    switches.link.macros = !switches.link.macros;
    let switches = core.build_plan(switches).unwrap();
    let mut answer = link_req(&id, &[2, 3], Some(1));
    answer.copy_reset_main = Some(vec![linkstone_app::wire::LinkThing::Keybinds]);
    let answer = core.build_plan(answer).unwrap();
    let ids = [&a, &fewer, &switches, &answer].map(|p| p.plan_id.clone());
    for (i, x) in ids.iter().enumerate() {
        for y in &ids[i + 1..] {
            assert_ne!(x, y);
        }
    }
    // The disk changes: the same request is another plan.
    std::fs::write(fx.p(3).join("Later.lua"), b"-- later\n").unwrap();
    let later = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert_ne!(later.plan_id, a.plan_id);
}

#[test]
fn a_crash_mid_run_is_finished_or_put_back_at_the_next_start() {
    let fx = Fx::build(
        |v| {
            let one = v.add_account(acc(1));
            one.add_character("Silvermoon", "Thunderhoof");
            v.add_account(acc(2));
            v.add_account(acc(3));
        },
        true,
    );
    let faulty = fx.faulty.clone().unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    let before = fx.snap();
    let main_before = fx.main_snap(1);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    // Power cut at the second link being made.
    faulty.inject_named(ops::CREATE_DIR_LINK, 2, Fault::Crash);
    let crashed = catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {}));
    assert!(crashed.is_err(), "did not crash");
    faulty.reset();
    drop(core);

    // The next start.
    let core = fx.start();
    let d = detail(&core, &id);
    assert_ne!(d["card"]["kind"], json!("lookOnly"), "{d}");
    assert!(fx.linked_to(2, 1), "the first account had finished");
    assert!(fx.is_real(3) || fx.linked_to(3, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));
    let s = st(&d);
    assert_eq!(s[0], "main");
    // Linking again completes the job.
    let res = apply(
        &core,
        &core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap(),
    );
    assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    assert!(fx.linked_to(2, 1) && fx.linked_to(3, 1));
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
}

#[test]
fn recovery_reports_what_it_did() {
    let fx = Fx::build(
        |v| {
            v.add_account(acc(1));
            v.add_account(acc(2));
        },
        true,
    );
    let faulty = fx.faulty.clone().unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
    // Crash right after the link is made at its temporary name: before it is in place,
    // so recovery puts the account back.
    faulty.inject_named(ops::CREATE_DIR_LINK, 1, Fault::CrashAfter);
    assert!(catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {})).is_err());
    faulty.reset();
    drop(core);
    let core = AppCore::new(CoreConfig {
        app_dir: fx.app_dir.path().join("io.example.linkstone"),
        product_dbs: Vec::new(),
        platform: fx.platform(),
        session: Arc::new(FixedSession(Session::normal())),
        sync_roots: Vec::new(),
        user_profile: None,
        documents: None,
        app_version: "t".into(),
        webview_version: None,
        run_from_zip: false,
        game_wait: Duration::from_millis(5),
    });
    let _ = core.add_picked_folder(fx.install.root());
    // Before recovery, changes are refused.
    assert!(core.build_plan(link_req(&id, &[2], Some(1))).is_err());
    let d = detail(&core, &id);
    assert_eq!(d["card"]["reason"], json!("waitingToTidy"), "{d}");
    let rep = to_json(&core.recover_pending());
    let mentioned =
        rep["finished"].as_array().unwrap().len() + rep["rolledBack"].as_array().unwrap().len();
    assert_eq!(mentioned, 1, "{rep}");
    assert_eq!(rep["safeMode"], json!([]));
    assert!(fx.is_real(2) || fx.linked_to(2, 1));
}

/// One stored id set from Linkstone's own `app-settings.json`.
fn stored_ids(fx: &Fx, key: &str) -> Vec<String> {
    let path = fx
        .app_dir
        .path()
        .join("io.example.linkstone")
        .join("app-settings.json");
    let v: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    v[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn stored_hidden(fx: &Fx) -> Vec<String> {
    stored_ids(fx, "hiddenVersions")
}

fn stored_removed(fx: &Fx) -> Vec<String> {
    stored_ids(fx, "removedVersions")
}

/// DECISIONS 2026-12-09, late: hiding is only about the list. A hidden version with an
/// unfinished run is recovered at the next start, and a link, an update and an Undo on a
/// hidden version work exactly as on a shown one; History keeps its entries.
#[test]
fn a_hidden_version_is_recovered_linked_updated_and_undone_as_any_other() {
    let fx = Fx::build(
        |v| {
            v.add_account(acc(1))
                .add_character("Silvermoon", "Thunderhoof");
            v.add_account(acc(2));
            v.add_account(acc(3));
        },
        true,
    );
    // A second version (an old install), so Retail is not the last one shown.
    fx.install
        .version("_classic_", "wow_classic", "WowClassic.exe")
        .add_account(acc(1));
    let faulty = fx.faulty.clone().unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    core.set_version_hidden(&id, true).unwrap();
    let hidden = |core: &AppCore| {
        core.scan(false)
            .versions
            .iter()
            .find(|v| v.id.0 == id)
            .unwrap()
            .hidden
    };
    assert!(hidden(&core));
    let before = fx.snap();
    let main_before = fx.main_snap(1);

    // A power cut mid-run on the hidden version.
    let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
    faulty.reset();
    faulty.inject_named(ops::CREATE_DIR_LINK, 1, Fault::CrashAfter);
    assert!(catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {})).is_err());
    faulty.reset();
    drop(core);

    // The next start: the interrupted run needs the person, so it is sent as shown (R7-1)
    // while the stored set keeps it; recovery runs for it all the same, and once that is
    // finished it is hidden again.
    let core = fx.open();
    assert!(!hidden(&core), "shown while its run is unfinished");
    assert!(!core.version_detail(&id).unwrap().version.hidden);
    assert!(stored_hidden(&fx).contains(&id), "the stored set is kept");
    assert!(core.build_plan(link_req(&id, &[2], Some(1))).is_err());
    let rep = to_json(&core.recover_pending());
    assert!(hidden(&core), "hidden again once recovery has finished");
    let mentioned =
        rep["finished"].as_array().unwrap().len() + rep["rolledBack"].as_array().unwrap().len();
    assert_eq!(mentioned, 1, "{rep}");
    assert_eq!(rep["safeMode"], json!([]));
    assert!(fx.is_real(2) || fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));

    // Link, then Undo, on the hidden version.
    let linked = run(&core, link_req(&id, &[2, 3], Some(1)), 2);
    assert!(fx.linked_to(2, 1) && fx.linked_to(3, 1));
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
    let mid = fx.snap();
    let u = core
        .undo(linked.history_id.as_deref().unwrap(), &NO, None, &|_| {})
        .unwrap();
    assert_eq!(u.done, 2, "{u:?}");
    assert!(fx.is_real(2) && fx.is_real(3));
    assert_nothing_lost(&mid, &fx.snap());

    // Link again, then the main's keybinds change and are updated.
    run(&core, link_req(&id, &[2, 3], Some(1)), 2);
    std::fs::write(
        fx.account_dir(1).join("bindings-cache.wtf"),
        b"bind 1 NEW\n",
    )
    .unwrap();
    assert_eq!(
        st(&detail(&core, &id)),
        ["main", "needsUpdate", "needsUpdate"]
    );
    // An update available is a routine nudge, not something broken: it stays hidden.
    assert!(hidden(&core), "an update available does not show it");
    let updated = run(&core, req(&id, PlanKind::Update), 2);
    assert!(updated.history_id.is_some());
    assert_eq!(
        std::fs::read(fx.account_dir(2).join("bindings-cache.wtf")).unwrap(),
        b"bind 1 NEW\n"
    );
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);

    // History keeps every entry of the hidden version, in the full list too.
    let h = to_json(&core.history(None).unwrap());
    let ours = h["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["versionId"] == json!(id))
        .count();
    assert!(ours >= 4, "{h}");
    assert!(hidden(&core), "still hidden");
}

/// Removing an old install from the list is only about the list, as hiding is. A removed
/// version with an unfinished run is recovered at the next start; the game check still
/// holds for it; a link and an Undo on it work as on any other; History keeps its
/// entries. While its run is unfinished it is back in the list (R7-1).
#[test]
fn a_removed_old_install_is_recovered_checked_linked_and_undone_as_any_other() {
    let fx = Fx::build(
        |v| {
            v.add_account(acc(1))
                .add_character("Silvermoon", "Thunderhoof");
            v.add_account(acc(2))
                .add_character("Silvermoon", "Embervale");
            v.add_account(acc(3));
        },
        true,
    );
    // Battle.net lists Classic only: Retail (the version worked on) is an old install.
    std::fs::write(
        fx.install.root().join(".build.info"),
        "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\neu|1|0123|4567|5.5.1.1|wow_classic\n",
    )
    .unwrap();
    let c = fx
        .install
        .version("_classic_", "wow_classic", "WowClassic.exe");
    c.add_account(acc(1))
        .add_character("Mirage Raceway", "Oakhand");
    c.add_account(acc(2))
        .add_character("Mirage Raceway", "Fernwood");
    let faulty = fx.faulty.clone().unwrap();
    let core = fx.start();
    let id = retail_of(&core);
    core.set_version_removed(&id, true).unwrap();
    let removed = |core: &AppCore| {
        let s = core.scan(false);
        let v = s.versions.iter().find(|v| v.id.0 == id).unwrap();
        assert!(v.old_install, "{v:?}");
        v.removed
    };
    assert!(removed(&core));
    let before = fx.snap();
    let main_before = fx.main_snap(1);

    // A power cut mid-run on the removed version.
    let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
    faulty.reset();
    faulty.inject_named(ops::CREATE_DIR_LINK, 1, Fault::CrashAfter);
    assert!(catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {})).is_err());
    faulty.reset();
    drop(core);

    // The next start: the interrupted run needs the person, so it is sent as not removed
    // (R7-1) while the stored set keeps it; recovery runs for it all the same, and once
    // that is finished it is removed again.
    let core = fx.open();
    assert!(
        !removed(&core),
        "back in the list while its run is unfinished"
    );
    assert!(!core.version_detail(&id).unwrap().version.removed);
    assert!(stored_removed(&fx).contains(&id), "the stored set is kept");
    assert!(core.build_plan(link_req(&id, &[2], Some(1))).is_err());
    let rep = to_json(&core.recover_pending());
    assert!(removed(&core), "removed again once recovery has finished");
    let mentioned =
        rep["finished"].as_array().unwrap().len() + rep["rolledBack"].as_array().unwrap().len();
    assert_eq!(mentioned, 1, "{rep}");
    assert_eq!(rep["safeMode"], json!([]));
    assert!(fx.is_real(2) || fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));

    // The game check holds for it.
    fx.game.running.store(true, Ordering::SeqCst);
    assert_eq!(
        to_json(&core.blockers(&id).unwrap()),
        json!([{"kind": "gameRunning"}])
    );
    fx.game.running.store(false, Ordering::SeqCst);

    // Link, then Undo, on the removed version.
    let linked = run(&core, link_req(&id, &[2, 3], Some(1)), 2);
    assert!(fx.linked_to(2, 1) && fx.linked_to(3, 1));
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
    let mid = fx.snap();
    let u = core
        .undo(linked.history_id.as_deref().unwrap(), &NO, None, &|_| {})
        .unwrap();
    assert_eq!(u.done, 2, "{u:?}");
    assert!(fx.is_real(2) && fx.is_real(3));
    assert_nothing_lost(&mid, &fx.snap());

    // History keeps its entries.
    let h = to_json(&core.history(None).unwrap());
    let ours = h["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["versionId"] == json!(id))
        .count();
    assert!(ours >= 2, "{h}");
    assert!(removed(&core), "still removed");
}

#[test]
fn a_read_only_file_answered_both_ways() {
    for replace in [false, true] {
        let fx = Fx::retail();
        let core = fx.start();
        let id = fx.id(&core);
        let target = fx.account_dir(2).join("bindings-cache.wtf");
        // The read-only attribute on Windows, the Locked flag on macOS.
        set_read_only(fx.install.guard(), &target, true);
        let asked = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
        assert_eq!(
            to_json(&asked.questions),
            json!([{"kind": "replaceReadOnly", "accountId": acc(2), "thing": "keybinds"}]),
            "{asked:?}"
        );
        let mut r = link_req(&id, &[2, 3], Some(1));
        // Agreed for WoW2's keybinds, or nothing agreed (`[]`): left alone and still listed.
        r.replace_read_only = Some(if replace {
            vec![ReadOnlyFile {
                account_id: acc(2),
                thing: linkstone_app::wire::LinkThing::Keybinds,
            }]
        } else {
            vec![]
        });
        let plan = core.build_plan(r).unwrap();
        if replace {
            assert!(plan.questions.is_empty(), "{plan:?}");
        } else {
            assert_eq!(to_json(&plan.questions), to_json(&asked.questions));
        }
        let before = fx.snap();
        let res = apply(&core, &plan);
        assert_eq!(res.done, 2, "{res:?}");
        assert_nothing_lost(&before, &fx.snap());
        let now = std::fs::read(&target).unwrap();
        let main = std::fs::read(fx.account_dir(1).join("bindings-cache.wtf")).unwrap();
        assert_eq!(now == main, replace, "replace = {replace}");
        set_read_only(fx.install.guard(), &target, false);
    }
}

#[test]
fn a_look_only_version_refuses_changes() {
    let fx = Fx::retail();
    // A damaged line in the middle of the history (CR-03).
    let dir = fx.v.path().join("Linkstone");
    std::fs::create_dir_all(&dir).unwrap();
    let good = linkstone_core::journal::encode_line(&linkstone_core::journal::Record {
        v: 1,
        seq: 3,
        op: linkstone_core::model::OpId::new(),
        unit: None,
        step: "commit".into(),
        phase: linkstone_core::journal::Phase::Done,
        ts: "2026-12-01T10:00:00Z".into(),
        data: json!({}),
    })
    .unwrap();
    std::fs::write(dir.join("journal.jsonl"), format!("not json\n{good}\n")).unwrap();
    let before = fx.snap();
    let core = fx.start();
    let id = fx.id(&core);
    let d = detail(&core, &id);
    assert_eq!(d["card"]["kind"], json!("lookOnly"), "{d}");
    assert_eq!(d["card"]["reason"], json!("historyDamaged"), "{d}");
    let rep = to_json(&core.recover_pending());
    assert_eq!(rep["safeMode"], json!([id.clone()]), "{rep}");
    match core.build_plan(link_req(&id, &[2, 3], Some(1))) {
        Err(e) => assert_eq!(e.code, ErrorCode::LookOnly, "{e:?}"),
        Ok(p) => {
            let r = apply(&core, &p);
            assert!(r.refused.is_some(), "{r:?}");
        }
    }
    assert_same(&before, &fx.snap());
}

#[test]
fn the_look_only_flag_is_off_in_this_build() {
    let fx = Fx::retail();
    let core = fx.start();
    assert!(!core.app_info().look_only);
}

#[test]
fn the_journals_main_wins_over_a_stale_preference() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    let mut r = req(&id, PlanKind::ChangeMain);
    r.new_main = Some(acc(2));
    r.winner = Some(Winner::Current);
    let res = apply(&core, &core.build_plan(r).unwrap());
    assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    let change = res.history_id.unwrap();
    drop(core);

    // The preferences' copy of the main goes back to the old one (lost, restored, edited).
    let prefs = fx
        .app_dir
        .path()
        .join("io.example.linkstone")
        .join("preferences.json");
    let mut p: Value = serde_json::from_slice(&std::fs::read(&prefs).unwrap()).unwrap();
    assert_eq!(p["versions"][&id]["main"], json!(acc(2)));
    p["versions"][&id]["main"] = json!(acc(1));
    std::fs::write(&prefs, serde_json::to_vec_pretty(&p).unwrap()).unwrap();

    let core = fx.start();
    let d = detail(&core, &id);
    assert_eq!(d["main"], json!(acc(2)), "{d}");
    assert_eq!(st(&d), ["linked", "main", "linked"], "{d}");
    let plan = core.build_plan(req(&id, PlanKind::Update)).unwrap();
    assert!(
        plan.accounts.iter().all(|a| a.account_id != acc(2)),
        "{plan:?}"
    );
    // History and bring back agree about the main change, and the preview is built with
    // the journal's main.
    let h = to_json(&core.history(Some(&id)).unwrap());
    let entry = h["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == json!(change))
        .unwrap()
        .clone();
    match core.preview_undo(&change, None, &NO) {
        Ok(pv) => assert_eq!(entry["undoable"], json!(true), "{pv:?} {entry}"),
        Err(e) => assert_eq!(entry["undoable"], json!(false), "{e:?} {entry}"),
    }
    // The cache is corrected.
    let p: Value = serde_json::from_slice(&std::fs::read(&prefs).unwrap()).unwrap();
    assert_eq!(p["versions"][&id]["main"], json!(acc(2)));
}

// ---------------------------------------------------------------------------------------
// The engine's revised behaviour, through the commands

#[test]
fn after_a_change_to_an_unlinked_main_the_card_is_the_ordinary_update() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    run(&core, link_req(&id, &[2], Some(1)), 1);
    let mut r = req(&id, PlanKind::ChangeMain);
    r.new_main = Some(acc(3));
    r.winner = Some(Winner::Current);
    let res = apply(&core, &core.build_plan(r).unwrap());
    assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    let d = detail(&core, &id);
    // WoW2's copies really are the old main's: the same card as when the main's own
    // keybinds, macros or layout change.
    assert_eq!(d["card"]["kind"], json!("mainChanged"), "{d}");
    assert_eq!(d["card"]["count"], json!(1), "{d}");
    assert!(
        d["card"]["things"]
            .as_array()
            .unwrap()
            .contains(&json!("keybinds")),
        "{d}"
    );
    let two = row(&d, 2);
    assert_eq!(two["conditions"], json!(["changed"]), "{two}");
    assert_eq!(two["reason"], Value::Null, "{two}");
    let plan = core.build_plan(req(&id, PlanKind::Update)).unwrap();
    assert_eq!(plan.kind, PlanKind::Update);
    assert!(
        plan.accounts.iter().any(|a| a.account_id == acc(2)),
        "{plan:?}"
    );
}

#[test]
fn the_main_folder_replaced_mid_run_puts_the_current_account_back_and_stops() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    let before = fx.snap();
    let fired = AtomicBool::new(false);
    let main_p = fx.p(1);
    let aside = fx.account_dir(1).join("SavedVariables moved by hand");
    let res = core
        .apply_plan(&plan.plan_id, &|e| {
            let v = to_json(&e);
            if v["kind"] == "accountStep"
                && v["accountId"] == json!(acc(3))
                && v["step"] != "waiting"
                && !fired.swap(true, Ordering::SeqCst)
            {
                // Someone swaps the main's folder for another one while WoW3 is changed.
                use linkstone_core::platform::Fs;
                Native::default().move_exclusive(&main_p, &aside).unwrap();
                linkstone_testkit::tree::mkdir(fx.install.guard(), &main_p);
                std::fs::write(main_p.join("Replacement.lua"), b"-- someone else\n").unwrap();
            }
        })
        .unwrap();
    assert!(fired.load(Ordering::SeqCst));
    assert_eq!(res.main_folder_changed, Some(true), "{res:?}");
    assert_eq!(res.done, 1, "{res:?}");
    assert!(fx.linked_to(2, 1) || fx.is_real(2));
    assert!(fx.is_real(3), "the current account is put back");
    assert!(
        res.failed.iter().any(|f| f.account_id == acc(3)),
        "the interface is told: {res:?}"
    );
    assert_no_full_path(&fx, &to_json(&res));
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_folder_appearing_in_the_way_mid_run_is_left_alone() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
        v.add_account_without_settings(acc(3));
    });
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    let before = fx.snap();
    let p3 = fx.p(3);
    let fired = AtomicBool::new(false);
    let res = core
        .apply_plan(&plan.plan_id, &|e| {
            let v = to_json(&e);
            if v["kind"] == "accountStep"
                && v["accountId"] == json!(acc(3))
                && v["step"] == "linking"
                && !fired.swap(true, Ordering::SeqCst)
            {
                // The game (or the user) makes WoW3's settings folder now.
                linkstone_testkit::tree::mkdir(fx.install.guard(), &p3);
                std::fs::write(p3.join("Appeared.lua"), b"-- new\n").unwrap();
            }
        })
        .unwrap();
    assert!(fired.load(Ordering::SeqCst));
    assert_eq!(res.done, 1, "{res:?}");
    assert_eq!(res.failed.len(), 1, "{res:?}");
    assert_eq!(res.failed[0].account_id, acc(3));
    assert!(fx.linked_to(2, 1));
    assert!(fx.is_real(3));
    assert_eq!(std::fs::read(p3.join("Appeared.lua")).unwrap(), b"-- new\n");
    assert_no_full_path(&fx, &to_json(&res));
    assert_nothing_lost(&before, &fx.snap());
    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "notLinked"], "{d}");
}

#[test]
fn settings_holding_a_link_are_linked_and_come_back_with_it() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
    });
    let inner_target = fx.install.elsewhere().join("Shared addon data");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &inner_target);
    std::fs::write(inner_target.join("Data.lua"), b"-- shared\n").unwrap();
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(2).join("Shared"), &inner_target);
    let outside_before = Snapshot::take(&inner_target);
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
    let two = to_json(&plan.accounts[0]);
    assert_eq!(two["include"], json!(true), "{two}");
    assert!(
        two["notes"]
            .as_array()
            .unwrap()
            .contains(&json!({"kind": "linksInsideKept", "count": 1})),
        "{two}"
    );
    let r = apply(&core, &plan);
    assert_eq!(r.done, 1, "{r:?}");
    assert!(fx.linked_to(2, 1));
    let u = core
        .undo(r.history_id.as_deref().unwrap(), &NO, None, &|_| {})
        .unwrap();
    assert_eq!(u.done, 1, "{u:?}");
    assert!(fx.is_real(2));
    let inner = fx.p(2).join("Shared");
    assert!(matches!(
        Native::default().inspect(&inner),
        Ok(Node::DirLink(_))
    ));
    assert_eq!(
        std::fs::canonicalize(&inner).unwrap(),
        std::fs::canonicalize(&inner_target).unwrap()
    );
    assert_same(&outside_before, &Snapshot::take(&inner_target));
}

#[test]
fn bringing_back_something_from_before_a_main_change_is_refused() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let first = first_run(&fx, &core, &id).history_id.unwrap();
    let mut r = req(&id, PlanKind::ChangeMain);
    r.new_main = Some(acc(2));
    r.winner = Some(Winner::Current);
    let res = apply(&core, &core.build_plan(r).unwrap());
    assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    let before = fx.snap();
    let e = core.preview_undo(&first, None, &NO).unwrap_err();
    assert_eq!(e.code, ErrorCode::MainChangedSince, "{e:?}");
    assert_eq!(e.detail.as_deref(), Some("Change the main back first"));
    let u = core.undo(&first, &NO, None, &|_| {}).unwrap();
    assert_eq!(u.refused.map(|e| e.code), Some(ErrorCode::MainChangedSince));
    assert_eq!(u.done, 0);
    assert_same(&before, &fx.snap());
}

#[test]
fn a_look_only_version_shows_the_recovery_step() {
    let fx = Fx::build(
        |v| {
            let one = v.add_account(acc(1));
            one.add_character("Silvermoon", "Thunderhoof");
            v.add_account(acc(2));
        },
        true,
    );
    let faulty = fx.faulty.clone().unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
    // Power cut right after WoW2's new link was made at its temporary name...
    faulty.inject_named(ops::CREATE_DIR_LINK, 1, Fault::CrashAfter);
    assert!(catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {})).is_err());
    faulty.reset();
    drop(core);
    // ...and before the next start something replaced that link with a folder of its own.
    let native = Native::default();
    let temp = std::fs::read_dir(fx.account_dir(2))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name().is_some_and(|n| n != "SavedVariables")
                && matches!(native.inspect(p), Ok(Node::DirLink(_)))
        })
        .expect("the link at its temporary name");
    let Ok(Node::DirLink(l)) = native.inspect(&temp) else {
        unreachable!()
    };
    native.remove_dir_link(&temp, &l.stored_target).unwrap();
    linkstone_testkit::tree::mkdir(fx.install.guard(), &temp);
    std::fs::write(temp.join("Someone else's.lua"), b"-- not Linkstone's\n").unwrap();
    let before = fx.snap();

    let core = fx.open();
    let rep = to_json(&core.recover_pending());
    assert_eq!(rep["safeMode"], json!([id.clone()]), "{rep}");
    // R6-2: recovery's `needsAttention` lines (the engine's step, masked) name no account
    // folder, realm or character; the card's own step (`attention[].help`, shown on
    // screen only) keeps the real place so it can be found by hand.
    assert!(
        !rep["needsAttention"].as_array().unwrap().is_empty(),
        "{rep}"
    );
    assert_no_account_names(&rep);
    let att = rep["attention"].as_array().expect("attention").clone();
    assert!(!att.is_empty(), "{rep}");
    let kind = att[0]["kind"]["kind"].as_str().unwrap();
    assert!(
        [
            "settingsInTwoPlaces",
            "copiedFile",
            "unexpectedTempItem",
            "oldLinkGone",
            "changed"
        ]
        .contains(&kind),
        "{rep}"
    );
    assert_eq!(att[0]["nothingLost"], json!(true));
    let help = att[0]["help"].as_str().unwrap().to_string();
    assert!(!help.is_empty());
    let d = detail(&core, &id);
    assert_eq!(d["card"]["kind"], json!("lookOnly"), "{d}");
    assert_eq!(d["card"]["recoveryStep"], json!(help), "{d}");
    assert_eq!(d["version"]["card"]["recoveryStep"], json!(help));
    let s = to_json(&core.scan(false));
    assert_eq!(s["versions"][0]["card"]["recoveryStep"], json!(help));
    // And changes stay refused.
    match core.build_plan(link_req(&id, &[2], None)) {
        Err(_) => {}
        Ok(p) => assert!(apply(&core, &p).refused.is_some()),
    }
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_crash_after_the_backup_then_a_new_folder_at_p_loses_nothing() {
    // Power cut right after WoW2's settings moved into the backup (the move that takes
    // them away, found by trying each move in turn), then a new settings folder appears
    // before the next start. Recovery must lose neither.
    let found = (1..=12).find_map(|k| {
        let fx = Fx::build(
            |v| {
                let one = v.add_account(acc(1));
                one.add_character("Silvermoon", "Thunderhoof");
                v.add_account(acc(2));
            },
            true,
        );
        let faulty = fx.faulty.clone().unwrap();
        let core = fx.start();
        let id = fx.id(&core);
        let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
        faulty.inject_named(ops::MOVE_EXCLUSIVE, k, Fault::CrashAfter);
        let crashed = catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {})).is_err();
        faulty.reset();
        drop(core);
        (crashed && !fx.p(2).exists()).then_some(fx)
    });
    let fx = found.expect("a move takes WoW2's settings away");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &fx.p(2));
    std::fs::write(fx.p(2).join("Fresh.lua"), b"-- fresh\n").unwrap();
    let before = fx.snap();
    let core = fx.open();
    let rep = to_json(&core.recover_pending());
    // Every content is still somewhere (a second copy Linkstone itself had made of a file
    // may be gone: its own temporary copies are tidied, I-11).
    let have = fx.snap().contents();
    let lost: Vec<_> = before
        .contents()
        .into_keys()
        .filter(|k| !have.contains_key(k))
        .collect();
    assert!(lost.is_empty(), "lost: {lost:?}");
    // WoW2's settings are back and the folder that appeared is kept in the backup.
    assert!(fx.p(2).join("WeakAuras.lua").is_file());
    // Either put back with the new folder kept somewhere, or look-only with a step.
    let rolled = !rep["rolledBack"].as_array().unwrap().is_empty();
    let attention = rep.get("attention").is_some();
    assert!(rolled || attention, "{rep}");
}

// ---------------------------------------------------------------------------------------
// Unlinking some accounts, bringing back for some, History across versions

fn prefs_include(fx: &Fx, id: &str, n: u32) -> Value {
    let p = fx
        .app_dir
        .path()
        .join("io.example.linkstone")
        .join("preferences.json");
    let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    v["versions"][id]["accounts"][acc(n)]["include"].clone()
}

#[test]
fn unlink_one_of_three_accounts() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
        v.add_account(acc(3));
        v.add_account(acc(4));
    });
    let core = fx.start();
    let id = fx.id(&core);
    run(&core, link_req(&id, &[2, 3, 4], Some(1)), 3);

    // Refused: nothing chosen, or the main.
    let nothing = BuildPlanRequest {
        kind: PlanKind::Unlink,
        ..link_req(&id, &[], None)
    };
    assert!(core.build_plan(nothing).is_err());
    let the_main = BuildPlanRequest {
        kind: PlanKind::Unlink,
        ..link_req(&id, &[1], None)
    };
    assert!(core.build_plan(the_main).is_err());

    let before = fx.snap();
    let main_before = fx.main_snap(1);
    let unlink = BuildPlanRequest {
        kind: PlanKind::Unlink,
        ..link_req(&id, &[3], None)
    };
    let plan = core.build_plan(unlink).unwrap();
    assert_eq!(plan.kind, PlanKind::Unlink);
    let ids: Vec<&str> = plan
        .accounts
        .iter()
        .map(|a| a.account_id.as_str())
        .collect();
    assert_eq!(ids, [acc(3).as_str()], "{plan:?}");
    let r = apply(&core, &plan);
    assert_eq!(r.done, 1, "{r:?}");
    assert!(fx.is_real(3) && fx.linked_to(2, 1) && fx.linked_to(4, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert_same(&main_before, &fx.main_snap(1));

    let d = detail(&core, &id);
    assert_eq!(st(&d), ["main", "linked", "notLinked", "linked"], "{d}");
    assert_eq!(row(&d, 3)["include"], json!(false));
    assert_eq!(row(&d, 3)["reason"], json!("turnedOff"));
    // Switched off, so the Home card does not ask to link it again.
    assert_eq!(d["card"]["kind"], json!("linked"), "{d}");
    assert_eq!(prefs_include(&fx, &id, 3), json!(false));
    let h = to_json(&core.history(Some(&id)).unwrap());
    assert_eq!(h["entries"][0]["kind"], json!("unlinkAll"), "{h}");
    assert_eq!(h["entries"][0]["accountIds"], json!([acc(3)]), "{h}");

    // A later link that includes it switches it back on.
    run(&core, link_req(&id, &[2, 3, 4], None), 1);
    assert!(fx.linked_to(3, 1));
    assert_eq!(prefs_include(&fx, &id, 3), json!(true));
    assert_eq!(
        st(&detail(&core, &id)),
        ["main", "linked", "linked", "linked"]
    );
}

#[test]
fn unlink_all_switches_every_account_off() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    run(&core, req(&id, PlanKind::UnlinkAll), 2);
    assert_eq!(prefs_include(&fx, &id, 2), json!(false));
    assert_eq!(prefs_include(&fx, &id, 3), json!(false));
    let d = detail(&core, &id);
    assert_eq!(d["card"], json!({"kind": "notLinked", "count": 2}), "{d}");
}

#[test]
fn bring_back_for_one_account_of_three() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
        v.add_account(acc(3));
        v.add_account(acc(4));
    });
    let core = fx.start();
    let id = fx.id(&core);
    let three_before = Snapshot::take(&fx.account_dir(3));
    let r = run(&core, link_req(&id, &[2, 3, 4], Some(1)), 3);
    let hid = r.history_id.unwrap();
    let pv = to_json(&core.preview_undo(&hid, Some(&[acc(3)]), &NO).unwrap());
    assert_eq!(pv["comesBack"], json!([acc(3)]), "{pv}");
    assert!(core.preview_undo(&hid, Some(&[]), &NO).is_err());
    let before = fx.snap();
    let u = core.undo(&hid, &NO, Some(&[acc(3)]), &|_| {}).unwrap();
    assert_eq!(u.done, 1, "{u:?}");
    assert!(fx.is_real(3) && fx.linked_to(2, 1) && fx.linked_to(4, 1));
    assert_same(&three_before, &Snapshot::take(&fx.account_dir(3)));
    assert_nothing_lost(&before, &fx.snap());
    let d = detail(&core, &id);
    assert_eq!(statuses(&d)[2].1, "notLinked", "{d}");
    assert_eq!(statuses(&d)[1].1, "linked");
    assert_eq!(statuses(&d)[3].1, "linked");
    let h = to_json(&core.history(Some(&id)).unwrap());
    assert_eq!(h["entries"][0]["kind"], json!("bringBack"));
    assert_eq!(h["entries"][0]["accountIds"], json!([acc(3)]), "{h}");
}

#[test]
fn history_across_two_versions_is_merged_newest_first() {
    let fx = Fx::retail();
    std::fs::write(
        fx.install.root().join(".build.info"),
        "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\neu|1|0123|4567|12.1.7.71319|wow\neu|1|0123|4567|1.60.1.71309|wowf\n",
    )
    .unwrap();
    let forever = fx.install.version("_forever_", "wowf", "Wow.exe");
    forever
        .add_account(acc(1))
        .add_character("93", "Ashwin-Thorne");
    forever.add_account(acc(2));
    let core = fx.start();
    let scan = core.scan(true);
    let id_of = |code| {
        scan.versions
            .iter()
            .find(|v| v.code == code)
            .unwrap()
            .id
            .0
            .clone()
    };
    let retail = id_of(linkstone_scan::VersionCode::Wow);
    let wowf = id_of(linkstone_scan::VersionCode::Wowf);
    let pause = || std::thread::sleep(Duration::from_millis(30));
    let a = run(&core, link_req(&retail, &[2], Some(1)), 1)
        .history_id
        .unwrap();
    pause();
    let b = run(&core, link_req(&wowf, &[2], Some(1)), 1)
        .history_id
        .unwrap();
    pause();
    let c = run(&core, link_req(&retail, &[2, 3], None), 1)
        .history_id
        .unwrap();
    let h = to_json(&core.history(None).unwrap());
    let got: Vec<(String, String)> = h["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["id"].as_str().unwrap().to_string(),
                e["versionId"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [(c, retail.clone()), (b, wowf.clone()), (a, retail.clone())],
        "{h}"
    );
    let by: Vec<&str> = h["storedByVersion"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["versionId"].as_str().unwrap())
        .collect();
    assert!(
        by.contains(&retail.as_str()) && by.contains(&wowf.as_str()),
        "{h}"
    );
    let total: u64 = h["storedByVersion"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["bytes"].as_u64().unwrap())
        .sum();
    assert_eq!(h["storedBytes"].as_u64().unwrap(), total);
}

#[test]
fn an_entry_from_before_a_main_change_names_the_old_main_until_changed_back() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let first = first_run(&fx, &core, &id).history_id.unwrap();
    let change = |to: u32| {
        let mut r = req(&id, PlanKind::ChangeMain);
        r.new_main = Some(acc(to));
        r.winner = Some(Winner::Current);
        let res = apply(&core, &core.build_plan(r).unwrap());
        assert!(res.refused.is_none() && res.failed.is_empty(), "{res:?}");
    };
    let entry = |core: &AppCore| {
        let h = to_json(&core.history(Some(&id)).unwrap());
        h["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == json!(first))
            .unwrap()
            .clone()
    };
    assert_eq!(entry(&core)["undoable"], json!(true));
    change(2);
    let e = entry(&core);
    assert_eq!(e["undoable"], json!(false), "{e}");
    assert_eq!(e["notUndoable"], json!("mainChangedSince"), "{e}");
    assert_eq!(e["mainThen"], json!(acc(1)), "{e}");
    change(1);
    let e = entry(&core);
    assert_eq!(e["undoable"], json!(true), "{e}");
    assert!(
        e.get("notUndoable").is_none() && e.get("mainThen").is_none(),
        "{e}"
    );
}

// ---------------------------------------------------------------------------------------
// Copy switches, the reset guard, what an account had before linking, backups

fn with_camera() -> LinkSet {
    LinkSet {
        camera: true,
        ..LinkSet::default()
    }
}

/// The settings switches the app evaluates with are the saved ones.
fn switch_camera(core: &AppCore, on: bool) {
    let mut s = core.get_settings();
    s.link.camera = on;
    core.set_settings(s);
}

#[test]
fn camera_settings_are_copied_as_chosen_and_watched() {
    let fx = Fx::retail();
    std::fs::write(
        fx.account_dir(1).join("config-cache.wtf"),
        b"SET cameraDistanceMaxZoomFactor \"2.6\"\nSET cameraSmoothStyle \"0\"\nSET uiScale \"0.8\"\n",
    )
    .unwrap();
    std::fs::write(
        fx.account_dir(2).join("config-cache.wtf"),
        b"SET cameraDistanceMaxZoomFactor \"1.9\"\nSET uiScale \"1.0\"\nSET ownThing \"1\"\n",
    )
    .unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    switch_camera(&core, true);
    let mut r = link_req(&id, &[2, 3], Some(1));
    r.link = with_camera();
    let plan = core.build_plan(r).unwrap();
    let two = to_json(&plan.accounts[0]);
    assert!(
        two["loses"].as_array().unwrap().contains(&json!("camera")),
        "{two}"
    );
    let changes = two["settingChanges"]
        .as_array()
        .expect("settingChanges")
        .clone();
    assert_eq!(changes[0]["group"], json!("camera"), "{two}");
    assert_eq!(changes[0]["changed"], json!(1), "{two}");
    assert_eq!(changes[0]["added"], json!(1), "{two}");
    let res = apply(&core, &plan);
    assert_eq!(res.done, 2, "{res:?}");
    let after = std::fs::read_to_string(fx.account_dir(2).join("config-cache.wtf")).unwrap();
    assert!(
        after.contains("cameraDistanceMaxZoomFactor \"2.6\""),
        "{after}"
    );
    assert!(
        after.contains("uiScale \"1.0\""),
        "only the chosen group travels: {after}"
    );
    assert!(after.contains("ownThing"), "{after}");
    let h = to_json(&core.history(Some(&id)).unwrap());
    assert!(
        h["entries"][0]["things"]
            .as_array()
            .unwrap()
            .contains(&json!("camera")),
        "{h}"
    );
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);

    // The main's camera changes: the ordinary update card names the camera.
    std::fs::write(
        fx.account_dir(1).join("config-cache.wtf"),
        b"SET cameraDistanceMaxZoomFactor \"2.0\"\nSET cameraSmoothStyle \"0\"\nSET uiScale \"0.8\"\n",
    )
    .unwrap();
    let d = detail(&core, &id);
    assert_eq!(d["card"]["kind"], json!("mainChanged"), "{d}");
    assert_eq!(d["card"]["things"], json!(["camera"]), "{d}");
    // Switched off, the camera stops counting.
    switch_camera(&core, false);
    let d = detail(&core, &id);
    assert_eq!(d["card"]["kind"], json!("linked"), "{d}");
}

#[test]
fn old_saved_switches_load_and_drop() {
    let fx = Fx::retail();
    let dir = fx.app_dir.path().join("io.example.linkstone");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("app-settings.json"),
        br#"{"schema":1,"link":{"addonSettings":true,"keybinds":false,"macros":true,"hudLayout":true,"gameSettings":true,"chatWindows":true},"showHiddenVersions":false,"includeOldAccounts":false,"foundLinkedDismissed":[]}"#,
    )
    .unwrap();
    let core = fx.start();
    let s = to_json(&core.get_settings());
    assert_eq!(
        s["link"],
        json!({"addonSettings": true, "keybinds": false, "macros": true, "hudLayout": true,
               "camera": false, "nameplates": false, "chatOptions": false, "gameplayOptions": false})
    );
}

#[test]
fn a_main_that_looks_wiped_is_left_out_until_answered() {
    let binds: String = (0..40).map(|i| format!("bind {i} ACTION{i}\n")).collect();
    let fx = Fx::retail();
    std::fs::write(fx.account_dir(1).join("bindings-cache.wtf"), &binds).unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    // The main's keybinds are wiped (a fresh install, a reset).
    std::fs::write(
        fx.account_dir(1).join("bindings-cache.wtf"),
        b"bind 1 JUMP\n",
    )
    .unwrap();
    let plan = core.build_plan(req(&id, PlanKind::Update)).unwrap();
    let q = to_json(&plan.questions);
    assert_eq!(q[0]["kind"], json!("mainLooksReset"), "{q}");
    assert_eq!(q[0]["thing"], json!("keybinds"), "{q}");
    assert_eq!(q[0]["before"], json!(40), "{q}");
    assert_eq!(q[0]["now"], json!(1), "{q}");
    // Unanswered: the keybinds stay as they are on the accounts.
    let _ = apply(&core, &plan);
    assert_eq!(
        std::fs::read_to_string(fx.account_dir(2).join("bindings-cache.wtf")).unwrap(),
        binds
    );
    // Answered: copied.
    let mut r = req(&id, PlanKind::Update);
    r.copy_reset_main = Some(vec![linkstone_app::wire::LinkThing::Keybinds]);
    let plan = core.build_plan(r).unwrap();
    assert!(plan.questions.is_empty(), "{plan:?}");
    let res = apply(&core, &plan);
    assert!(res.done >= 1, "{res:?}");
    assert_eq!(
        std::fs::read(fx.account_dir(2).join("bindings-cache.wtf")).unwrap(),
        b"bind 1 JUMP\n"
    );
}

#[test]
fn before_linking_names_the_entry_that_holds_it() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let op = first_run(&fx, &core, &id).history_id.unwrap();
    let d = detail(&core, &id);
    assert_eq!(row(&d, 2)["beforeLinking"]["historyId"], json!(op), "{d}");
    assert!(row(&d, 2)["beforeLinking"]["when"].is_string());
    assert!(row(&d, 1).get("beforeLinking").is_none());
    // Bringing it back for that account alone is accepted.
    let pv = to_json(&core.preview_undo(&op, Some(&[acc(2)]), &NO).unwrap());
    assert_eq!(pv["comesBack"], json!([acc(2)]));
}

#[test]
fn a_backup_copies_the_settings_folder_and_is_listed() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let dest = tempfile::tempdir().unwrap();
    let before = fx.snap();
    let events = Events::default();
    let r = core
        .backup_everything(&id, Some(dest.path().to_path_buf()), &|e| events.push(e))
        .unwrap();
    let path = PathBuf::from(r.path.clone().expect("a folder"));
    assert!(path.starts_with(dest.path()) && path.is_dir(), "{r:?}");
    assert!(r.files.unwrap() > 0 && r.bytes > 0, "{r:?}");
    assert!(r.unfinished.is_none() && r.cancelled.is_none(), "{r:?}");
    assert!(events.has("backupProgress"));
    assert_same(&before, &fx.snap());
    let h = to_json(&core.history(Some(&id)).unwrap());
    let e = &h["entries"][0];
    assert_eq!(e["kind"], json!("backup"), "{h}");
    assert_eq!(e["savedTo"], json!(path.to_string_lossy()), "{h}");
    assert_eq!(e["undoable"], json!(false));
    assert_eq!(e["backup"], json!({"kind": "ok"}));
    assert_eq!(
        core.restore_point_folder(e["id"].as_str().unwrap())
            .unwrap(),
        path
    );
    // Cancel picker: nothing happens.
    let none = core.backup_everything(&id, None, &|_| {}).unwrap();
    assert!(none.path.is_none() && none.bytes == 0);
}

#[test]
fn a_backup_never_writes_under_a_game_folder_and_refuses_one_as_destination() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let before = fx.snap();
    // Inside the game: refused with its own code.
    let e = core
        .backup_everything(&id, Some(fx.v.path().to_path_buf()), &|_| {})
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::DestinationInsideGame, "{e:?}");
    let missing = core
        .backup_everything(&id, Some(fx.app_dir.path().join("no such folder")), &|_| {})
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::DestinationNotUsable, "{missing:?}");
    // During a backup, the read-only wrapper still refuses any write under the game.
    let dest = tempfile::tempdir().unwrap();
    let tried = AtomicBool::new(false);
    let fs = core.platform().fs.clone();
    let target = fx.v.path().join("WTF").join("during-backup.txt");
    let r = core
        .backup_everything(&id, Some(dest.path().to_path_buf()), &|_| {
            if !tried.swap(true, Ordering::SeqCst) {
                assert!(fs.write_new_file(&target, b"x").is_err());
            }
        })
        .unwrap();
    assert!(tried.load(Ordering::SeqCst) && r.path.is_some());
    assert!(!target.exists());
    // The game running blocks a backup.
    fx.game.running.store(true, Ordering::SeqCst);
    let e = core
        .backup_everything(&id, Some(dest.path().to_path_buf()), &|_| {})
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::GameRunning, "{e:?}");
    fx.game.running.store(false, Ordering::SeqCst);
    assert_same(&before, &fx.snap());
}

#[test]
fn a_cancelled_backup_is_listed_unfinished_and_kept() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let dest = tempfile::tempdir().unwrap();
    let r = core
        .backup_everything(&id, Some(dest.path().to_path_buf()), &|_| {
            core.cancel_backup()
        })
        .unwrap();
    assert_eq!(r.cancelled, Some(true), "{r:?}");
    assert_eq!(r.unfinished, Some(true), "{r:?}");
    let path = PathBuf::from(r.path.unwrap());
    assert!(path.is_dir(), "the unfinished folder is never removed");
    let h = to_json(&core.history(Some(&id)).unwrap());
    let e = &h["entries"][0];
    assert_eq!(e["kind"], json!("backup"));
    assert_eq!(e["backup"]["kind"], json!("partial"), "{h}");
    assert_eq!(e["savedTo"], json!(path.to_string_lossy()));
}

// ---------------------------------------------------------------------------------------
// Review 3: closing while waiting, another user after an unlink, the report

#[test]
fn closing_while_only_waiting_for_the_game_cancels_and_changes_nothing() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    fx.game.running.store(true, Ordering::SeqCst);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    let events = Events::default();
    let before = fx.snap();
    std::thread::scope(|s| {
        let h = s.spawn(|| core.apply_plan(&plan.plan_id, &|e| events.push(e)).unwrap());
        assert!(eventually(|| events.has("blockedByGame")));
        // Nothing is held while it only waits: the close goes through and cancels.
        assert!(!core.close_guard().is_holding());
        assert_eq!(
            core.close_guard().request_close(),
            linkstone_app::close_guard::Decision::Allow
        );
        let r = h.join().unwrap();
        assert_eq!(r.cancelled, Some(true), "{r:?}");
        assert_eq!(r.done, 0);
    });
    fx.game.running.store(false, Ordering::SeqCst);
    assert_same(&before, &fx.snap());
    assert!(fx.is_real(2) && fx.is_real(3), "the plan was not applied");
    assert!(!core.close_guard().is_holding());
}

#[test]
fn a_close_while_accounts_change_is_held_until_the_run_ends() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    let held = AtomicBool::new(false);
    let r = core
        .apply_plan(&plan.plan_id, &|e| {
            let v = to_json(&e);
            if v["kind"] == "accountStep" && v["step"] == "linking" && !held.load(Ordering::SeqCst)
            {
                assert!(core.close_guard().is_holding());
                assert_eq!(
                    core.close_guard().request_close(),
                    linkstone_app::close_guard::Decision::Hold
                );
                held.store(true, Ordering::SeqCst);
            }
        })
        .unwrap();
    assert!(held.load(Ordering::SeqCst));
    assert_eq!(r.done, 2, "a held close never cancels a started run: {r:?}");
    assert!(!core.close_guard().is_holding());
}

#[test]
fn another_user_of_the_computer_is_told_an_unlinked_account_was_unlinked_on_purpose() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    first_run(&fx, &core, &id);
    let unlink = BuildPlanRequest {
        kind: PlanKind::Unlink,
        ..link_req(&id, &[3], None)
    };
    run(&core, unlink, 1);
    let d = detail(&core, &id);
    assert_eq!(row(&d, 3)["unlinkedByChoice"], json!(true), "{d}");
    assert!(row(&d, 2).get("unlinkedByChoice").is_none());
    drop(core);

    // Another user of the computer: their own (empty) preferences, the same install.
    let other = tempfile::tempdir().unwrap();
    let core = AppCore::new(CoreConfig {
        app_dir: other.path().join("io.example.linkstone"),
        product_dbs: Vec::new(),
        platform: fx.platform(),
        session: Arc::new(FixedSession(Session::normal())),
        sync_roots: Vec::new(),
        user_profile: None,
        documents: None,
        app_version: "t".into(),
        webview_version: None,
        run_from_zip: false,
        game_wait: Duration::from_millis(5),
    });
    let _ = core.add_picked_folder(fx.install.root());
    let _ = core.recover_pending();
    let d = detail(&core, &id);
    let three = row(&d, 3);
    assert_eq!(three["unlinkedByChoice"], json!(true), "{d}");
    assert_eq!(three["isNew"], json!(false), "{d}");
    // Linking it again clears it.
    run(&core, link_req(&id, &[2, 3], None), 1);
    assert!(
        row(&detail(&core, &id), 3)
            .get("unlinkedByChoice")
            .is_none()
    );
}

#[test]
fn the_report_says_the_build_the_switches_and_the_backups() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let dest = tempfile::tempdir().unwrap();
    core.backup_everything(&id, Some(dest.path().to_path_buf()), &|_| {})
        .unwrap();
    let report = core.copy_report();
    assert!(report.contains("Build: full"), "{report}");
    assert!(
        report.contains("Switches: addon settings on, keybinds on, macros on, HUD layout on, camera off, nameplates off, chat options off, gameplay options off"),
        "{report}"
    );
    assert!(report.contains("Backups recorded: 1"), "{report}");
    assert!(!report.contains(&dest.path().to_string_lossy().into_owned()));
}

// ---------------------------------------------------------------------------------------
// Blocking questions: asked, refused by name while unanswered, then answered and run

/// Files under the version's Linkstone folder (restore points) whose bytes are `bytes`.
fn kept_in_restore_point(fx: &Fx, bytes: &[u8]) -> bool {
    Snapshot::take(&fx.v.linkstone_dir())
        .entries
        .keys()
        .any(|p| {
            let full = fx.v.linkstone_dir().join(p);
            full.is_file() && std::fs::read(&full).ok().as_deref() == Some(bytes)
        })
}

fn refused_for(r: &ApplyResult) -> Value {
    let e = r
        .refused
        .as_ref()
        .unwrap_or_else(|| panic!("not refused: {r:?}"));
    assert_eq!(e.code, ErrorCode::QuestionsUnanswered, "{e:?}");
    to_json(e)["unanswered"].clone()
}

#[test]
fn existing_links_to_another_account_are_asked_about_before_the_main_replaces_them() {
    // Another tool linked WoW3 to WoW2's settings; the user picks WoW1 as the main.
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        let two = v.add_account(acc(2));
        two.add_character("Silvermoon", "Embervale");
        v.shared_account(acc(3), &two);
    });
    let twos = std::fs::read(fx.p(2).join("WeakAuras.lua")).unwrap();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert_eq!(
        to_json(&plan.questions),
        json!([{"kind": "othersUseAnotherMain", "accountId": acc(2), "count": 1}]),
        "{plan:?}"
    );
    // Unanswered: refused by name, nothing on disk changes.
    let before = fx.snap();
    let r = apply(&core, &plan);
    assert_eq!(refused_for(&r), json!(["othersUseAnotherMain"]));
    assert_eq!(r.done, 0);
    assert_same(&before, &fx.snap());
    assert!(fx.linked_to(3, 2));
    // Answered: it runs, and WoW2's own folder is kept in a restore point.
    let mut answered = link_req(&id, &[2, 3], Some(1));
    answered.replace_shared = Some(acc(2));
    let plan = core.build_plan(answered).unwrap();
    assert!(plan.questions.is_empty(), "{plan:?}");
    let r = apply(&core, &plan);
    assert!(r.refused.is_none(), "{r:?}");
    assert_eq!(r.done, 2, "{r:?}");
    assert!(fx.linked_to(2, 1) && fx.linked_to(3, 1));
    assert_nothing_lost(&before, &fx.snap());
    assert!(
        kept_in_restore_point(&fx, &twos),
        "WoW2's settings are not in a restore point"
    );
    assert_eq!(st(&detail(&core, &id)), ["main", "linked", "linked"]);
}

#[test]
fn a_bring_back_with_a_damaged_link_record_is_asked_then_accepted() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
    });
    let inner_target = fx.install.elsewhere().join("Shared addon data");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &inner_target);
    std::fs::write(inner_target.join("Data.lua"), b"-- shared\n").unwrap();
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(2).join("Shared"), &inner_target);
    let core = fx.start();
    let id = fx.id(&core);
    let r = run(&core, link_req(&id, &[2], Some(1)), 1);
    let hid = r.history_id.clone().unwrap();
    // The restore point's record of the links taken out is damaged.
    let record = Snapshot::take(&fx.v.linkstone_dir())
        .entries
        .keys()
        .map(|p| fx.v.linkstone_dir().join(p))
        .find(|p| p.file_name().is_some_and(|n| n == "links-taken-out.json"))
        .expect("a links-taken-out record");
    std::fs::write(&record, b"{ damaged").unwrap();

    let pv = to_json(&core.preview_undo(&hid, None, &NO).unwrap());
    assert_eq!(
        pv["questions"],
        json!([{"kind": "changedLinks", "accountId": acc(2), "reason": "recordDamaged"}]),
        "{pv}"
    );
    assert_eq!(pv["comesBack"], json!([acc(2)]), "{pv}");
    let before = fx.snap();
    let u = core.undo(&hid, &NO, None, &|_| {}).unwrap();
    assert_eq!(refused_for(&u), json!(["changedLinks"]));
    assert_same(&before, &fx.snap());
    assert!(fx.linked_to(2, 1));

    let yes = changed_links_for(&[2]);
    let pv = to_json(&core.preview_undo(&hid, None, &yes).unwrap());
    assert_eq!(pv["questions"], json!([]), "{pv}");
    let u = core.undo(&hid, &yes, None, &|_| {}).unwrap();
    assert!(u.refused.is_none(), "{u:?}");
    assert_eq!(u.done, 1, "{u:?}");
    assert!(fx.is_real(2));
    // The history's own record put the inner link back.
    let inner = fx.p(2).join("Shared");
    assert_eq!(
        std::fs::canonicalize(&inner).unwrap(),
        std::fs::canonicalize(&inner_target).unwrap()
    );
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_partly_missing_restore_point_is_asked_then_brought_back() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let r = first_run(&fx, &core, &id);
    let hid = r.history_id.clone().unwrap();
    // One addon file of WoW2's restore point deleted by the user.
    let victim = Snapshot::take(&fx.v.linkstone_dir())
        .entries
        .keys()
        .map(|p| fx.v.linkstone_dir().join(p))
        .find(|p| {
            p.ends_with(
                PathBuf::from("files")
                    .join("WTF")
                    .join("Account")
                    .join(acc(2))
                    .join("SavedVariables")
                    .join("Details.lua"),
            )
        })
        .expect("WoW2's restore point");
    {
        use linkstone_core::platform::Fs;
        let g = fx.install.guard();
        let away = fx.install.elsewhere().join("deleted-by-user");
        Native::default()
            .move_exclusive(&g.check(&victim), &g.check(&away))
            .unwrap();
    }
    let h = to_json(&core.history(None).unwrap());
    let entry = h["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == json!(hid))
        .unwrap()
        .clone();
    assert_eq!(entry["backup"]["kind"], json!("partial"), "{entry}");

    let pv = to_json(&core.preview_undo(&hid, None, &NO).unwrap());
    let partial: Vec<_> = pv["questions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["kind"] == "backupPartial")
        .collect();
    assert_eq!(partial.len(), 1, "{pv}");
    let before = fx.snap();
    let u = core.undo(&hid, &NO, None, &|_| {}).unwrap();
    assert_eq!(refused_for(&u), json!(["backupPartial"]));
    assert_same(&before, &fx.snap());

    let shown = to_json(&core.preview_undo(&hid, None, &NO).unwrap());
    let yes = BringBackAnswers {
        accept_partial: vec![shown_partial(&shown)],
        ..NO
    };
    let pv = to_json(&core.preview_undo(&hid, None, &yes).unwrap());
    assert_eq!(pv["questions"], json!([]), "{pv}");
    let u = core.undo(&hid, &yes, None, &|_| {}).unwrap();
    assert!(u.refused.is_none(), "{u:?}");
    assert_eq!(u.done, 2, "{u:?}");
    assert!(fx.is_real(2) && fx.is_real(3));
    assert_nothing_lost(&before, &fx.snap());
}

#[test]
fn a_change_of_main_without_choosing_whose_settings_win_is_refused_by_name() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    run(&core, link_req(&id, &[2], Some(1)), 1);
    let before = fx.snap();
    let mut r = req(&id, PlanKind::ChangeMain);
    r.new_main = Some(acc(3));
    let plan = core.build_plan(r).unwrap();
    assert_eq!(
        to_json(&plan.questions),
        json!([{"kind": "whichSettingsWin", "newMain": acc(3)}]),
        "{plan:?}"
    );
    let res = apply(&core, &plan);
    assert_eq!(refused_for(&res), json!(["whichSettingsWin"]));
    assert_same(&before, &fx.snap());
}

#[test]
fn take_over_is_asked_on_the_card_and_never_blocks() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.outside_shared_account(acc(2));
        v.add_account(acc(3));
    });
    let core = fx.start();
    let id = fx.id(&core);
    core.set_main(&id, &acc(1), false).unwrap();
    assert_eq!(
        detail(&core, &id)["card"]["question"],
        json!("outsideFolder")
    );
    // Unanswered: the plan runs for the others; WoW2 is left as it is.
    let plan = core.build_plan(link_req(&id, &[2, 3], None)).unwrap();
    assert!(plan.questions.is_empty(), "{plan:?}");
    let two = plan
        .accounts
        .iter()
        .find(|a| a.account_id == acc(2))
        .unwrap();
    assert!(
        to_json(two)["notes"]
            .as_array()
            .unwrap()
            .contains(&json!({"kind": "sharedOutside"})),
        "{two:?}"
    );
    let before = fx.snap();
    let r = apply(&core, &plan);
    assert!(r.refused.is_none(), "{r:?}");
    assert_eq!(r.done, 1, "{r:?}");
    assert!(fx.linked_to(3, 1) && !fx.linked_to(2, 1));
    assert_nothing_lost(&before, &fx.snap());
    // Answered through `takeOver` (the end-to-end run is
    // `take_over_an_account_another_tool_pointed_elsewhere`).
    let mut r = link_req(&id, &[2, 3], None);
    r.take_over = Some(vec![acc(2)]);
    let plan = core.build_plan(r).unwrap();
    assert!(plan.questions.is_empty(), "{plan:?}");
    assert_eq!(apply(&core, &plan).done, 1);
    assert!(fx.linked_to(2, 1));
}

#[test]
fn a_bring_back_asking_two_questions_names_each_until_both_are_answered() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
    });
    let inner_target = fx.install.elsewhere().join("Shared addon data");
    linkstone_testkit::tree::mkdir(fx.install.guard(), &inner_target);
    std::fs::write(inner_target.join("Data.lua"), b"-- shared\n").unwrap();
    linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(2).join("Shared"), &inner_target);
    let core = fx.start();
    let id = fx.id(&core);
    let r = run(&core, link_req(&id, &[2], Some(1)), 1);
    let hid = r.history_id.clone().unwrap();
    let in_points = |end: &str| {
        Snapshot::take(&fx.v.linkstone_dir())
            .entries
            .keys()
            .map(|p| fx.v.linkstone_dir().join(p))
            .find(|p| p.ends_with(end))
            .unwrap_or_else(|| panic!("no {end} in a restore point"))
    };
    // The record of links taken out is damaged, and one addon file of the point is gone.
    std::fs::write(in_points("links-taken-out.json"), b"{ damaged").unwrap();
    {
        use linkstone_core::platform::Fs;
        let g = fx.install.guard();
        let victim = in_points("Details.lua");
        let away = fx.install.elsewhere().join("deleted-by-user");
        Native::default()
            .move_exclusive(&g.check(&victim), &g.check(&away))
            .unwrap();
    }
    let kinds = |pv: &Value| -> Vec<String> {
        pv["questions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q["kind"].as_str().unwrap().to_string())
            .collect()
    };
    let pv = to_json(&core.preview_undo(&hid, None, &NO).unwrap());
    let mut both = kinds(&pv);
    both.sort();
    assert_eq!(both, ["backupPartial", "changedLinks"], "{pv}");

    let before = fx.snap();
    let partial_only = BringBackAnswers {
        accept_partial: vec![shown_partial(&pv)],
        ..NO
    };
    let links_only = changed_links_for(&[2]);
    let u = core.undo(&hid, &NO, None, &|_| {}).unwrap();
    let mut named: Vec<String> = serde_json::from_value(refused_for(&u)).unwrap();
    named.sort();
    assert_eq!(named, ["backupPartial", "changedLinks"]);
    let u = core.undo(&hid, &partial_only, None, &|_| {}).unwrap();
    assert_eq!(refused_for(&u), json!(["changedLinks"]));
    assert_eq!(
        kinds(&to_json(
            &core.preview_undo(&hid, None, &partial_only).unwrap()
        )),
        ["changedLinks"]
    );
    let u = core.undo(&hid, &links_only, None, &|_| {}).unwrap();
    assert_eq!(refused_for(&u), json!(["backupPartial"]));
    assert_same(&before, &fx.snap());

    let all = BringBackAnswers {
        accept_partial: partial_only.accept_partial.clone(),
        accept_changed_links: vec![acc(2)],
    };
    let u = core.undo(&hid, &all, None, &|_| {}).unwrap();
    assert!(u.refused.is_none(), "{u:?}");
    assert_eq!(u.done, 1, "{u:?}");
    assert!(fx.is_real(2));
    assert_nothing_lost(&before, &fx.snap());
}

// ---------------------------------------------------------------------------------------
// Each answer names what it answers (fourth review L4-5)

#[test]
fn changed_links_answered_for_one_account_while_another_is_asked_is_refused() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
        v.add_account(acc(3));
    });
    for n in [2, 3] {
        let target = fx.install.elsewhere().join(format!("Shared {n}"));
        linkstone_testkit::tree::mkdir(fx.install.guard(), &target);
        std::fs::write(target.join("Data.lua"), b"-- shared\n").unwrap();
        linkstone_testkit::tree::junction(fx.install.guard(), &fx.p(n).join("Shared"), &target);
    }
    let core = fx.start();
    let id = fx.id(&core);
    let r = run(&core, link_req(&id, &[2, 3], Some(1)), 2);
    let hid = r.history_id.clone().unwrap();
    for rec in Snapshot::take(&fx.v.linkstone_dir())
        .entries
        .keys()
        .map(|p| fx.v.linkstone_dir().join(p))
        .filter(|p| p.file_name().is_some_and(|n| n == "links-taken-out.json"))
    {
        std::fs::write(&rec, b"{ damaged").unwrap();
    }
    // Previewed for WoW2 only; the undo covers both.
    let pv = to_json(&core.preview_undo(&hid, Some(&[acc(2)]), &NO).unwrap());
    assert_eq!(
        pv["questions"],
        json!([{"kind": "changedLinks", "accountId": acc(2), "reason": "recordDamaged"}])
    );
    let before = fx.snap();
    let u = core
        .undo(&hid, &changed_links_for(&[2]), None, &|_| {})
        .unwrap();
    assert_eq!(refused_for(&u), json!(["changedLinks"]));
    let asked = to_json(&u.refused.as_ref().unwrap().questions);
    assert!(
        asked.as_array().unwrap().contains(
            &json!({"kind": "changedLinks", "accountId": acc(3), "reason": "recordDamaged"})
        ),
        "{asked}"
    );
    assert_same(&before, &fx.snap());
    // Naming both (and one more, ignored) runs it.
    let u = core
        .undo(&hid, &changed_links_for(&[2, 3, 9]), None, &|_| {})
        .unwrap();
    assert!(u.refused.is_none(), "{u:?}");
    assert_eq!(u.done, 2, "{u:?}");
}

#[test]
fn a_partial_backup_answered_for_other_counts_is_refused() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let hid = first_run(&fx, &core, &id).history_id.unwrap();
    let in_point = |n: u32, file: &str| {
        Snapshot::take(&fx.v.linkstone_dir())
            .entries
            .keys()
            .map(|p| fx.v.linkstone_dir().join(p))
            .find(|p| {
                p.ends_with(
                    PathBuf::from("files")
                        .join("WTF")
                        .join("Account")
                        .join(acc(n))
                        .join("SavedVariables")
                        .join(file),
                )
            })
            .unwrap()
    };
    // WoW2's restore point lost one file; previewed for WoW2 alone.
    move_away(&fx, &in_point(2, "Details.lua"), "gone-2");
    let shown = to_json(&core.preview_undo(&hid, Some(&[acc(2)]), &NO).unwrap());
    let counts = shown_partial(&shown);
    // Afterwards WoW3's lost two; the undo covers both accounts.
    move_away(&fx, &in_point(3, "Details.lua"), "gone-3a");
    move_away(&fx, &in_point(3, "WeakAuras.lua"), "gone-3b");
    let answered = BringBackAnswers {
        accept_partial: vec![counts],
        ..NO
    };
    let before = fx.snap();
    let u = core.undo(&hid, &answered, None, &|_| {}).unwrap();
    assert_eq!(refused_for(&u), json!(["backupPartial"]));
    let asked: Vec<PartialCounts> = to_json(&u.refused.as_ref().unwrap().questions)
        .as_array()
        .unwrap()
        .iter()
        .filter(|q| q["kind"] == "backupPartial")
        .map(|q| PartialCounts {
            have: q["have"].as_u64().unwrap(),
            total: q["total"].as_u64().unwrap(),
        })
        .collect();
    assert!(asked.iter().any(|c| *c != counts), "{asked:?}");
    assert_same(&before, &fx.snap());
    // Every count asked now, named: it runs.
    let u = core
        .undo(
            &hid,
            &BringBackAnswers {
                accept_partial: asked,
                ..NO
            },
            None,
            &|_| {},
        )
        .unwrap();
    assert!(u.refused.is_none(), "{u:?}");
    assert_eq!(u.done, 2, "{u:?}");
    assert_nothing_lost(&before, &fx.snap());
}

fn move_away(fx: &Fx, from: &std::path::Path, name: &str) {
    use linkstone_core::platform::Fs;
    let g = fx.install.guard();
    let away = fx.install.elsewhere().join(name);
    Native::default()
        .move_exclusive(&g.check(from), &g.check(&away))
        .unwrap();
}

#[test]
fn replace_shared_answered_for_another_account_is_refused() {
    let fx = Fx::new(|v| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        let two = v.add_account(acc(2));
        two.add_character("Silvermoon", "Embervale");
        v.shared_account(acc(3), &two);
    });
    let core = fx.start();
    let id = fx.id(&core);
    // The links lead to WoW2; the answer names WoW3.
    let mut r = link_req(&id, &[2, 3], Some(1));
    r.replace_shared = Some(acc(3));
    let plan = core.build_plan(r).unwrap();
    assert_eq!(
        to_json(&plan.questions),
        json!([{"kind": "othersUseAnotherMain", "accountId": acc(2), "count": 1}])
    );
    let before = fx.snap();
    let res = apply(&core, &plan);
    assert_eq!(refused_for(&res), json!(["othersUseAnotherMain"]));
    assert_same(&before, &fx.snap());
    assert!(fx.linked_to(3, 2));
}

// ---------------------------------------------------------------------------------------
// R5-1: a file locked during the run; no full path in any error detail

/// R5-1: a keybinds file made read-only while another account is being changed fails
/// its own account with `planChanged` (the interface offers to review again), names the
/// file inside the game folder only, and leaves it exactly as it was. The other account
/// is linked as usual.
#[test]
fn a_file_locked_during_the_run_fails_that_account_with_plan_changed() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert!(plan.questions.is_empty(), "{plan:?}");
    let before = fx.snap();
    let locked: Mutex<Option<(u32, PathBuf)>> = Mutex::new(None);
    let events = Events::default();
    let res = core
        .apply_plan(&plan.plan_id, &|e| {
            let v = to_json(&e);
            let mut l = locked.lock().unwrap();
            if v["kind"] == "accountDone" && l.is_none() {
                // The other account's keybinds are locked once this one is done: after
                // the plan was checked again under the lock, before that account's turn.
                let other = if v["accountId"] == json!(acc(2)) {
                    3
                } else {
                    2
                };
                let t = fx.account_dir(other).join("bindings-cache.wtf");
                set_read_only(fx.install.guard(), &t, true);
                *l = Some((other, t));
            }
            events.push(e);
        })
        .unwrap();
    let (other, t) = locked
        .lock()
        .unwrap()
        .clone()
        .expect("one account finished");
    assert_eq!(res.done, 1, "{res:?}");
    assert_eq!(res.failed.len(), 1, "{res:?}");
    let f = &res.failed[0];
    assert_eq!(f.account_id, acc(other));
    assert_eq!(f.error.code, ErrorCode::PlanChanged, "{res:?}");
    let d = f.error.detail.as_deref().unwrap_or_default();
    assert!(d.contains("bindings-cache.wtf"), "{d}");
    assert!(d.contains("read-only"), "{d}");
    assert_no_full_path(&fx, &to_json(&res));
    // The file is named inside the game folder with the account folder hidden.
    let shown = std::path::Path::new("WTF")
        .join("Account")
        .join("*")
        .join("bindings-cache.wtf");
    assert!(d.contains(&*shown.to_string_lossy()), "{d}");
    assert_no_account_names(&to_json(&res));
    // The progress event for it says the same.
    let failed_event: Vec<Value> = events
        .0
        .lock()
        .unwrap()
        .iter()
        .map(to_json)
        .filter(|v| v["kind"] == "accountFailed")
        .collect();
    assert_eq!(failed_event.len(), 1, "{failed_event:?}");
    assert_eq!(failed_event[0]["accountId"], json!(acc(other)));
    assert_eq!(failed_event[0]["error"]["code"], json!("planChanged"));
    assert_eq!(failed_event[0]["rolledBack"], json!(true));
    // Left exactly as it was, still read-only; that account put back, the other linked.
    assert_eq!(
        std::fs::read(&t).unwrap(),
        format!("{} bindings-cache.wtf\n", acc(other)).into_bytes()
    );
    assert!(
        linkstone_core::platform::Fs::file_info(&Native::default(), &t)
            .unwrap()
            .attributes
            .read_only,
        "unlocked"
    );
    assert!(fx.is_real(other), "the locked account is put back");
    assert!(fx.linked_to(5 - other, 1), "the other account is linked");
    assert_nothing_lost(&before, &fx.snap());
    set_read_only(fx.install.guard(), &t, false);
}

/// The fake install's own temp folder name (unique to this test) and the app data
/// folder's: a full path to anything under either would carry one of them.
fn full_path_tokens(fx: &Fx) -> Vec<String> {
    let name = |p: &std::path::Path| p.file_name().unwrap().to_string_lossy().into_owned();
    let test_dir = fx.install.root().parent().unwrap();
    vec![name(test_dir), name(fx.app_dir.path())]
}

/// Nothing in `v` (a result as the interface receives it, every error's detail in it)
/// holds a full path.
fn assert_no_full_path(fx: &Fx, v: &Value) {
    let text = v.to_string();
    for t in full_path_tokens(fx) {
        assert!(
            !text.contains(&t),
            "a full path ({t}) reached the interface: {text}"
        );
    }
}

/// Every error detail in `v`, and recovery's notes (`needsAttention`), with every string
/// inside them.
fn details(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k == "detail" || k == "needsAttention" {
                    strings(x, out);
                } else {
                    details(x, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| details(x, out)),
        _ => {}
    }
}

fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Object(m) => m.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

/// AP-06: no error detail in `v` names the fake install's account folders (the
/// Battle.net account number), or its realm or character. `v` itself carries account ids
/// elsewhere (they are the folder names); only the details are checked.
fn assert_no_account_names(v: &Value) {
    let mut found = Vec::new();
    details(v, &mut found);
    for d in &found {
        for secret in [LOGIN, "Silvermoon", "Thunderhoof"] {
            assert!(!d.contains(secret), "{secret} reached an error detail: {d}");
        }
    }
}

/// A fault built for a fixture (some carry a path inside its install).
type FaultFor = Box<dyn Fn(&Fx) -> Fault>;

/// Every error detail that can come back from a run carries no full path: the path is
/// relative to the game version's folder, or its last two names; and no account folder
/// name (the account number), realm or character (AP-06). Each failure kind that
/// can be driven through the commands on a fake install: a platform call failing in
/// each way the engine words (in use, no permission, no space, a link or a file on the
/// path, a name already taken, anything else), before the run (a refusal) and inside an
/// account (a failed account), and recovery failing at the next start.
#[test]
fn no_error_detail_carries_a_full_path() {
    use linkstone_core::platform::PlatformErrorKind as K;
    let setup = |v: &Version| {
        let one = v.add_account(acc(1));
        one.add_character("Silvermoon", "Thunderhoof");
        v.add_account(acc(2));
    };
    // A full path inside the install, for the kinds that carry one of their own.
    let deep = |fx: &Fx| fx.account_dir(2).join("SavedVariables");
    let kinds: Vec<(&str, FaultFor)> = vec![
        ("in use", Box::new(|_| Fault::sharing_violation())),
        ("no permission", Box::new(|_| Fault::access_denied())),
        ("no space", Box::new(|_| Fault::disk_full())),
        ("name taken", Box::new(|_| Fault::already_exists())),
        ("other", Box::new(|_| Fault::Fail(K::Other, Some(1)))),
        (
            "a link on the path",
            Box::new(move |fx| Fault::Fail(K::ComponentIsLink { at: deep(fx) }, None)),
        ),
        (
            "a file on the path",
            Box::new(move |fx| Fault::Fail(K::ComponentNotDirectory { at: deep(fx) }, None)),
        ),
        (
            "a link changed",
            Box::new(move |fx| {
                Fault::Fail(
                    K::TargetMismatch {
                        found: deep(fx).into_os_string(),
                    },
                    None,
                )
            }),
        ),
    ];
    let mut seen_failed = 0;
    let mut seen_refused = 0;
    for (name, fault) in &kinds {
        // Inside an account: the first move of the run (its settings set aside), and
        // before the run: the first folder Linkstone makes for itself.
        for (op, inside) in [(ops::MOVE_EXCLUSIVE, true), (ops::CREATE_DIR, false)] {
            let fx = Fx::build(setup, true);
            let faulty = fx.faulty.clone().unwrap();
            let core = fx.start();
            let id = fx.id(&core);
            let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
            faulty.reset();
            // In use and no permission are tried again (PM-01): fail every try.
            let tries = if name.starts_with("in use") || name.starts_with("no permission") {
                10
            } else {
                1
            };
            for nth in 1..=tries {
                faulty.inject_named(op, nth, fault(&fx));
            }
            let res = core.apply_plan(&plan.plan_id, &|e| {
                let _ = to_json(&e);
            });
            let v = match &res {
                Ok(r) => to_json(r),
                Err(e) => to_json(e),
            };
            assert_no_full_path(&fx, &v);
            assert_no_account_names(&v);
            match &res {
                Ok(r) if !r.failed.is_empty() => seen_failed += 1,
                Ok(r) if r.refused.is_some() => seen_refused += 1,
                Err(_) => seen_refused += 1,
                Ok(r) => assert!(
                    !inside || r.done == 1,
                    "{name} at {op}: neither failed nor done: {v}"
                ),
            }
        }
    }
    assert!(seen_failed >= kinds.len(), "{seen_failed} failed accounts");
    assert!(seen_refused >= 1, "{seen_refused} refusals");

    // Recovery failing at the next start: a crash mid-run, then a platform call failing
    // while recovery puts the account back.
    for (name, fault) in &kinds {
        let fx = Fx::build(setup, true);
        let faulty = fx.faulty.clone().unwrap();
        let core = fx.start();
        let id = fx.id(&core);
        let plan = core.build_plan(link_req(&id, &[2], Some(1))).unwrap();
        faulty.reset();
        faulty.inject_named(ops::CREATE_DIR_LINK, 1, Fault::CrashAfter);
        assert!(catch_crash(|| core.apply_plan(&plan.plan_id, &|_| {})).is_err());
        drop(core);
        faulty.reset();
        // Every change recovery tries fails.
        for n in 1..=50 {
            faulty.inject_at(n, fault(&fx));
        }
        let core = fx.open();
        let rep = to_json(&core.recover_pending());
        assert_no_full_path(&fx, &rep);
        assert_no_account_names(&rep);
        assert!(
            rep["rolledBack"] == json!([]) && rep["finished"] == json!([]),
            "recovery, {name}: the fault was not met: {rep}"
        );
        // Whatever recovery left, what the version then shows carries none either.
        faulty.reset();
        assert_no_full_path(&fx, &detail(&core, &id));
        assert_no_account_names(&detail(&core, &id));
    }
}

// ---------------------------------------------------------------------------------------
// R6-4: "Next:" never suggests a hidden version; R6-2: a refused plan names no account

/// Retail and a live Classic, each with two played accounts and no main yet.
fn retail_and_classic() -> Fx {
    let fx = Fx::retail();
    std::fs::write(
        fx.install.root().join(".build.info"),
        "Branch!STRING:0|Active!DEC:1|Build Key!HEX:16|CDN Key!HEX:16|Version!STRING:0|Product!STRING:0\neu|1|0123|4567|12.1.7.71319|wow\neu|1|0123|4567|5.5.1.1|wow_classic\n",
    )
    .unwrap();
    let c = fx
        .install
        .version("_classic_", "wow_classic", "WowClassic.exe");
    c.add_account(acc(1))
        .add_character("Mirage Raceway", "Oakhand");
    c.add_account(acc(2))
        .add_character("Mirage Raceway", "Fernwood");
    fx
}

fn retail_of(core: &AppCore) -> String {
    core.scan(false)
        .versions
        .iter()
        .find(|v| v.code == linkstone_scan::VersionCode::Wow)
        .unwrap()
        .id
        .0
        .clone()
}

fn classic_of(core: &AppCore) -> String {
    core.scan(false)
        .versions
        .iter()
        .find(|v| v.code == linkstone_scan::VersionCode::WowClassic)
        .unwrap()
        .id
        .0
        .clone()
}

#[test]
fn next_suggests_a_shown_version_and_never_a_hidden_one() {
    // Shown: Classic is suggested after Retail's first run.
    let fx = retail_and_classic();
    let core = fx.start();
    let (retail, classic) = (retail_of(&core), classic_of(&core));
    let r = run(&core, link_req(&retail, &[2, 3], Some(1)), 2);
    assert_eq!(r.next_version.as_deref(), Some(classic.as_str()), "{r:?}");

    // Hidden: not suggested.
    let fx = retail_and_classic();
    let core = fx.start();
    let (retail, classic) = (retail_of(&core), classic_of(&core));
    core.set_version_hidden(&classic, true).unwrap();
    let r = run(&core, link_req(&retail, &[2, 3], Some(1)), 2);
    assert_eq!(r.next_version, None, "{r:?}");
}

/// R6-2: a plan the engine refuses to apply (`NotApplicable`: a blocker) comes back
/// refused with a detail that names blockers and questions by kind only.
#[test]
fn a_refused_plan_names_no_account() {
    let fx = Fx::retail();
    let core = fx.start();
    let id = fx.id(&core);
    // Something that is not a folder where Linkstone keeps its own: a blocker.
    let own = fx.v.path().join(linkstone_core::journal::LINKSTONE_DIR);
    assert!(!own.exists(), "Linkstone's folder exists before any run");
    std::fs::write(&own, b"not a folder").unwrap();
    let plan = core.build_plan(link_req(&id, &[2, 3], Some(1))).unwrap();
    assert!(!plan.blockers.is_empty(), "{plan:?}");
    let before = fx.snap();
    let res = apply(&core, &plan);
    let e = res.refused.as_ref().expect("refused");
    let v = to_json(&res);
    assert_no_account_names(&v);
    assert_no_full_path(&fx, &v);
    assert_eq!(res.done, 0);
    assert_nothing_lost(&before, &fx.snap());
    // The engine's refusal, by kind.
    let d = e.detail.as_deref().unwrap_or_default();
    assert!(d.contains("the plan cannot be applied"), "{d}");
    assert!(d.contains("restorePointsMoved"), "{d}");
    assert!(!d.contains(LOGIN), "{d}");
}
