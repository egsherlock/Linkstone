//! Drives units of steps through the journal (I-4, section 4).
//!
//! Records the engine writes, besides the core's `begin`, `commit`, `abandon`:
//! - `unit` (intent) `{u, spec}`: a unit starts; the spec holds every step.
//! - `step` / `adopted` (intent `{u, i}`, done `{u, i, out}`) around every step.
//! - `undo` (intent and done `{u, i}`) around putting a step back.
//! - `unit_commit` / `unit_abandon` (done `{u}`).
//!
//! The rule of section 4: before a unit's pivot (the link put in place, or the main's
//! folder moved) is done, put back; once it is done, finish. A unit that was being put
//! back keeps being put back.

use std::collections::{BTreeMap, BTreeSet};

use linkstone_core::journal::{Contents, Journal, Phase, Record, steps as core_steps};
use linkstone_core::model::{EncodedPath, OpId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::EngineError;
use crate::game::GameCheck;
use crate::steps::{self, Ctx, Probe, Step, StepError};

use crate::records::StepRecord;
pub(crate) use crate::records::{UNDO, UNIT, UNIT_ABANDON, UNIT_COMMIT};

/// Fallback name for a step record when a unit carries no names.
const STEP: &str = "step";

/// One account's work (or, for a main change, the whole change: MC-01's units share one
/// pivot).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitSpec {
    /// The account the unit is about, by folder name.
    pub account: Option<EncodedPath>,
    /// Every account the unit changes (more than one only for a main change).
    pub accounts: Vec<EncodedPath>,
    pub steps: Vec<Step>,
    /// Index of the step after which the unit is finished rather than put back.
    pub pivot: usize,
    /// What P was before (K0-K9 label), for history and reports.
    pub before: Option<String>,
    /// The journal name, account and extra data of each step (see [`crate::records`]).
    #[serde(default)]
    pub records: Vec<StepRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Committed,
    Abandoned,
}

/// A unit as the journal tells it.
#[derive(Debug, Clone)]
pub(crate) struct UnitView {
    pub spec: UnitSpec,
    pub intents: BTreeSet<usize>,
    pub outs: BTreeMap<usize, Value>,
    pub undo_intents: BTreeSet<usize>,
    pub undo_done: BTreeSet<usize>,
    pub end: Option<End>,
}

/// An operation as the journal tells it.
#[derive(Debug, Clone)]
pub(crate) struct OpView {
    pub op: OpId,
    pub first_seq: u64,
    pub ts: String,
    pub header: Option<Value>,
    pub units: BTreeMap<usize, UnitView>,
    pub end: Option<End>,
}

fn data_u(r: &Record) -> Option<usize> {
    r.data.get("u").and_then(Value::as_u64).map(|u| u as usize)
}
fn data_i(r: &Record) -> Option<usize> {
    r.data.get("i").and_then(Value::as_u64).map(|u| u as usize)
}

/// Group a journal's records by operation, in order of first record.
pub(crate) fn view(contents: &Contents) -> Vec<OpView> {
    let mut ops: Vec<OpView> = Vec::new();
    let mut index: BTreeMap<OpId, usize> = BTreeMap::new();
    for r in &contents.records {
        if r.step == core_steps::TORN_TAIL {
            continue;
        }
        let at = *index.entry(r.op).or_insert_with(|| {
            ops.push(OpView {
                op: r.op,
                first_seq: r.seq,
                ts: r.ts.clone(),
                header: None,
                units: BTreeMap::new(),
                end: None,
            });
            ops.len() - 1
        });
        let o = &mut ops[at];
        match (r.step.as_str(), r.phase) {
            (core_steps::BEGIN, _) => o.header = Some(r.data.clone()),
            (core_steps::COMMIT, Phase::Done) => o.end = Some(End::Committed),
            (core_steps::ABANDON, Phase::Done) => o.end = Some(End::Abandoned),
            (UNIT, _) => {
                if let (Some(u), Some(spec)) = (
                    data_u(r),
                    r.data
                        .get("spec")
                        .and_then(|s| serde_json::from_value::<UnitSpec>(s.clone()).ok()),
                ) {
                    o.units.insert(
                        u,
                        UnitView {
                            spec,
                            intents: BTreeSet::new(),
                            outs: BTreeMap::new(),
                            undo_intents: BTreeSet::new(),
                            undo_done: BTreeSet::new(),
                            end: None,
                        },
                    );
                }
            }
            (name, phase) if name != UNDO && r.data.get("i").is_some() => {
                if let (Some(u), Some(i)) = (data_u(r), data_i(r))
                    && let Some(uv) = o.units.get_mut(&u)
                {
                    match phase {
                        Phase::Intent => {
                            uv.intents.insert(i);
                        }
                        Phase::Done => {
                            uv.intents.insert(i);
                            uv.outs
                                .insert(i, r.data.get("out").cloned().unwrap_or(Value::Null));
                        }
                    }
                }
            }
            (UNDO, phase) => {
                if let (Some(u), Some(i)) = (data_u(r), data_i(r))
                    && let Some(uv) = o.units.get_mut(&u)
                {
                    match phase {
                        Phase::Intent => {
                            uv.undo_intents.insert(i);
                        }
                        Phase::Done => {
                            uv.undo_intents.insert(i);
                            uv.undo_done.insert(i);
                        }
                    }
                }
            }
            (UNIT_COMMIT, Phase::Done) => {
                if let Some(uv) = data_u(r).and_then(|u| o.units.get_mut(&u)) {
                    uv.end = Some(End::Committed);
                }
            }
            (UNIT_ABANDON, Phase::Done) => {
                if let Some(uv) = data_u(r).and_then(|u| o.units.get_mut(&u)) {
                    uv.end = Some(End::Abandoned);
                }
            }
            _ => {}
        }
    }
    ops
}

/// How one unit ended.
#[derive(Debug)]
pub(crate) enum UnitResult {
    Committed {
        notes: Vec<String>,
    },
    /// Put back exactly as it was (or as the journal says it was).
    RolledBack {
        error: EngineError,
    },
    /// The game was found running right before the pivot; the unit was put back (LK-02).
    GameStarted,
    /// Left unfinished: disk or journal in a state recovery must sort out, or one that
    /// matches no expected state (look-only). The run stops.
    Stuck {
        error: EngineError,
    },
}

/// Something that wants to know which step is about to run.
pub(crate) trait StepHook {
    fn before_step(&mut self, step: &Step);
    fn putting_back(&mut self);
}

pub(crate) struct NoHook;
impl StepHook for NoHook {
    fn before_step(&mut self, _step: &Step) {}
    fn putting_back(&mut self) {}
}

pub(crate) struct Runner<'a> {
    pub ctx: Ctx<'a>,
    pub journal: &'a Journal,
    pub op: OpId,
}

fn stuck(e: StepError) -> EngineError {
    match e {
        StepError::Failed(e) => e,
        StepError::Unknown(what) => {
            EngineError::Core(linkstone_core::CoreError::Unexpected { what })
        }
    }
}

impl Runner<'_> {
    fn rec(
        &self,
        spec: &UnitSpec,
        step: &str,
        phase: Phase,
        data: Value,
    ) -> Result<(), EngineError> {
        self.journal
            .append(self.op, spec.account.clone(), step, phase, data)?;
        Ok(())
    }

    /// Append a step record: its section 4 name, the account it touches, its extra data.
    fn rec_step(
        &self,
        spec: &UnitSpec,
        i: usize,
        phase: Phase,
        mut data: Value,
    ) -> Result<(), EngineError> {
        let (name, account) = match spec.records.get(i) {
            Some(r) => {
                if let (Value::Object(extra), Value::Object(d)) = (&r.extra, &mut data) {
                    for (k, v) in extra {
                        d.insert(k.clone(), v.clone());
                    }
                }
                (
                    r.name.as_str(),
                    r.account.clone().or_else(|| spec.account.clone()),
                )
            }
            None => (
                if matches!(spec.steps[i], Step::Adopt { .. }) {
                    core_steps::ADOPTED
                } else {
                    STEP
                },
                spec.account.clone(),
            ),
        };
        self.journal.append(self.op, account, name, phase, data)?;
        Ok(())
    }

    /// Run a unit from the start (exec).
    pub fn run_live(
        &self,
        u: usize,
        spec: &UnitSpec,
        game: Option<&dyn GameCheck>,
        hook: &mut dyn StepHook,
    ) -> UnitResult {
        if let Err(e) = self.rec(spec, UNIT, Phase::Intent, json!({ "u": u, "spec": spec })) {
            return UnitResult::Stuck { error: e };
        }
        let mut outs = vec![None; spec.steps.len()];
        self.advance(u, spec, &mut outs, 0, false, game, hook, &BTreeSet::new())
    }

    /// Run steps `from..` forward. `maybe_first`: step `from` has an intent and no done
    /// record, so the disk says whether it happened.
    #[allow(clippy::too_many_arguments)]
    fn advance(
        &self,
        u: usize,
        spec: &UnitSpec,
        outs: &mut [Option<Value>],
        from: usize,
        maybe_first: bool,
        game: Option<&dyn GameCheck>,
        hook: &mut dyn StepHook,
        undo_done: &BTreeSet<usize>,
    ) -> UnitResult {
        let mut notes = Vec::new();
        let n = spec.steps.len();
        for i in from..n {
            let step = &spec.steps[i];
            if maybe_first && i == from {
                match steps::probe(&self.ctx, &spec.steps, i, outs) {
                    Ok(Probe::Done) => {
                        if let Err(e) = self.rec_step(
                            spec,
                            i,
                            Phase::Done,
                            json!({ "u": u, "i": i, "out": Value::Null }),
                        ) {
                            return UnitResult::Stuck { error: e };
                        }
                        continue;
                    }
                    Ok(Probe::NotDone) => {}
                    Err(e) => return UnitResult::Stuck { error: stuck(e) },
                }
            } else {
                // LK-02: the game must still be closed right before the link goes in.
                if i == spec.pivot && game.is_some_and(|g| g.is_running()) {
                    let frontier = i.checked_sub(1);
                    return self.back(u, spec, outs, frontier, undo_done, hook, None);
                }
                hook.before_step(step);
                if let Err(e) = self.rec_step(spec, i, Phase::Intent, json!({ "u": u, "i": i })) {
                    return self.after_failure(u, spec, outs, i.checked_sub(1), e, hook);
                }
            }
            match steps::run(&self.ctx, &spec.steps, i, outs) {
                Ok(out) => {
                    outs[i] = Some(out.clone());
                    if let Err(e) =
                        self.rec_step(spec, i, Phase::Done, json!({ "u": u, "i": i, "out": out }))
                    {
                        return self.after_failure(u, spec, outs, Some(i), e, hook);
                    }
                }
                Err(StepError::Failed(e)) if step.irreversible() && i > spec.pivot => {
                    // The account is linked; only the old parked link is left over. The
                    // start-up sweep removes it later (EX-18).
                    notes.push(format!("left over: {e}"));
                }
                Err(StepError::Failed(e)) => {
                    return self.after_failure(u, spec, outs, Some(i), e, hook);
                }
                Err(e @ StepError::Unknown(_)) => return UnitResult::Stuck { error: stuck(e) },
            }
        }
        if let Err(e) = self.rec(spec, UNIT_COMMIT, Phase::Done, json!({ "u": u })) {
            return UnitResult::Stuck { error: e };
        }
        UnitResult::Committed { notes }
    }

    /// A step failed with an error (not an unknown state). Put the unit back if nothing
    /// irreversible is done yet; otherwise leave it for recovery.
    fn after_failure(
        &self,
        u: usize,
        spec: &UnitSpec,
        outs: &mut [Option<Value>],
        frontier: Option<usize>,
        error: EngineError,
        hook: &mut dyn StepHook,
    ) -> UnitResult {
        let irreversible_done =
            frontier.is_some_and(|f| spec.steps[..=f].iter().any(Step::irreversible));
        if irreversible_done {
            return UnitResult::Stuck { error };
        }
        self.back(u, spec, outs, frontier, &BTreeSet::new(), hook, Some(error))
    }

    /// Put back steps `frontier` down to 0.
    #[allow(clippy::too_many_arguments)]
    fn back(
        &self,
        u: usize,
        spec: &UnitSpec,
        outs: &[Option<Value>],
        frontier: Option<usize>,
        undo_done: &BTreeSet<usize>,
        hook: &mut dyn StepHook,
        cause: Option<EngineError>,
    ) -> UnitResult {
        hook.putting_back();
        if let Some(f) = frontier {
            for j in (0..=f).rev() {
                if undo_done.contains(&j) {
                    continue;
                }
                if let Err(e) = self.rec(spec, UNDO, Phase::Intent, json!({ "u": u, "i": j })) {
                    return UnitResult::Stuck { error: e };
                }
                if let Err(e) = steps::undo(&self.ctx, &spec.steps, j, outs) {
                    return UnitResult::Stuck { error: stuck(e) };
                }
                if let Err(e) = self.rec(spec, UNDO, Phase::Done, json!({ "u": u, "i": j })) {
                    return UnitResult::Stuck { error: e };
                }
            }
        }
        if let Err(e) = self.rec(spec, UNIT_ABANDON, Phase::Done, json!({ "u": u })) {
            return UnitResult::Stuck { error: e };
        }
        match cause {
            Some(error) => UnitResult::RolledBack { error },
            None => UnitResult::GameStarted,
        }
    }

    /// Reconcile an unfinished unit from what is on disk (section 4, start-up recovery).
    pub fn reconcile(&self, u: usize, view: &UnitView, hook: &mut dyn StepHook) -> UnitResult {
        let spec = &view.spec;
        let n = spec.steps.len();
        let mut outs: Vec<Option<Value>> = (0..n).map(|i| view.outs.get(&i).cloned()).collect();
        let frontier = view.intents.iter().next_back().copied();
        let cause = || {
            Some(EngineError::Core(linkstone_core::CoreError::Unexpected {
                what: "interrupted".into(),
            }))
        };
        if !view.undo_intents.is_empty() {
            return self.back(u, spec, &outs, frontier, &view.undo_done, hook, cause());
        }
        let Some(f) = frontier else {
            return self.back(u, spec, &outs, None, &view.undo_done, hook, cause());
        };
        let f_done = view.outs.contains_key(&f);
        let pivot_done = if spec.pivot < f {
            true
        } else if spec.pivot == f {
            if f_done {
                true
            } else {
                match steps::probe(&self.ctx, &spec.steps, f, &outs) {
                    Ok(Probe::Done) => true,
                    Ok(Probe::NotDone) => false,
                    Err(e) => return UnitResult::Stuck { error: stuck(e) },
                }
            }
        } else {
            false
        };
        if pivot_done {
            let (from, maybe) = if f_done { (f + 1, false) } else { (f, true) };
            match self.advance(u, spec, &mut outs, from, maybe, None, hook, &view.undo_done) {
                // A verify that fails while finishing puts the unit back if it can.
                UnitResult::RolledBack { error } => UnitResult::RolledBack { error },
                other => other,
            }
        } else {
            self.back(u, spec, &outs, Some(f), &view.undo_done, hook, cause())
        }
    }
}
