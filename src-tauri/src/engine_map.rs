//! Between the engine's types and the contract's: the version input the engine is given,
//! and plans, progress, errors and history turned into the shapes of `src/api/CONTRACT.md`.
//! Pure functions; nothing here touches the disk.

use std::collections::BTreeSet;

use linkstone_core::ErrorCode as CoreCode;
use linkstone_core::model::{AccountId, ShareSet};
use linkstone_engine as engine;
use linkstone_engine::{Loss, Note as ENote, Question as EQuestion};
use linkstone_scan::codes::VersionCode;
use linkstone_scan::detect::Version;
use linkstone_scan::settings::Preferences;
use linkstone_scan::status::{Reason, VersionStatus};
use linkstone_scan::view::LinkThing;
use linkstone_scan::view::{BlockerView, StatusReasonView};

use crate::wire::{
    AccountPlan, AccountStep, Attention, AttentionKind, ChangedLinksReason, ErrorCode, FinishNote,
    HeldBackReason, LinkSet, PlanNote, PlanQuestion, ProgressEvent, QuestionKind, SettingChange,
    UiError,
};

/// How players name a version, for restore point notes ("How to put this back.txt").
pub fn version_name(code: VersionCode) -> &'static str {
    match code {
        VersionCode::Wow => "Retail",
        VersionCode::Wowt => "Retail test realm",
        VersionCode::Wowxptr => "Retail test realm (XPTR)",
        VersionCode::WowBeta => "Retail beta",
        VersionCode::Wowdev => "Retail alpha",
        VersionCode::WowClassic => "Classic",
        VersionCode::WowClassicPtr => "Classic test realm",
        VersionCode::WowClassicEra => "Classic Era",
        VersionCode::WowClassicEraPtr => "Classic Era test realm",
        VersionCode::WowAnniversary => "Anniversary",
        VersionCode::Wowf => "Forever",
        VersionCode::WowClassicBeta => "Forever test",
        VersionCode::WowClassicTitan => "Titan",
    }
}

/// The engine's view of a version: its folder, accounts by folder name with the names
/// the interface uses, and the main (`main`, when given, overrides the evaluation's).
pub fn version_input(
    version: &Version,
    status: &VersionStatus,
    prefs: &Preferences,
    main: Option<AccountId>,
) -> engine::VersionInput {
    let vp = prefs.version(&version.id);
    engine::VersionInput {
        id: version.id.clone(),
        folder: version.path.clone(),
        name: version_name(version.code).to_string(),
        product: Some(version.code.code().to_string()),
        accounts: version
            .accounts
            .iter()
            .map(|a| engine::AccountInput {
                id: a.id.clone(),
                folder: a.folder_name.clone(),
                label: vp
                    .and_then(|p| p.account(&a.id))
                    .and_then(|p| p.nickname.clone())
                    .unwrap_or_else(|| a.licence_name.clone()),
            })
            .collect(),
        main: main.or_else(|| status.main.clone()),
    }
}

pub fn share_set(l: &LinkSet) -> ShareSet {
    ShareSet {
        addon_settings: l.addon_settings,
        keybinds: l.keybinds,
        macros: l.macros,
        hud_layout: l.hud_layout,
        // Retired whole-file copies: settings travel as chosen groups instead.
        game_settings: false,
        chat_windows: false,
    }
}

/// The four settings switches for the engine's request.
pub fn setting_groups(l: &LinkSet) -> engine::SettingGroups {
    engine::SettingGroups {
        camera: l.camera,
        nameplates: l.nameplates,
        chat_options: l.chat_options,
        gameplay_options: l.gameplay_options,
    }
}

/// The contract's thing for an engine loss. The retired whole-file "game settings" and
/// "chat windows" have none (their settings now travel as groups).
pub fn thing(l: Loss) -> Option<LinkThing> {
    Some(match l {
        Loss::AddonSettings => LinkThing::AddonSettings,
        Loss::Keybinds => LinkThing::Keybinds,
        Loss::Macros => LinkThing::Macros,
        Loss::HudLayout => LinkThing::HudLayout,
        _ => return None,
    })
}

pub fn file_thing(f: engine::CopyFile) -> Option<LinkThing> {
    thing(f.loss())
}

/// The engine's whole file for a contract thing (keybinds, macros, HUD layout).
pub fn copy_file(t: LinkThing) -> Option<engine::CopyFile> {
    match t {
        LinkThing::Keybinds => Some(engine::CopyFile::Keybinds),
        LinkThing::Macros => Some(engine::CopyFile::Macros),
        LinkThing::HudLayout => Some(engine::CopyFile::HudLayout),
        _ => None,
    }
}

/// `copyResetMain` split into the engine's whole files and settings groups.
pub fn reset_answers(things: &[LinkThing]) -> (Vec<engine::CopyFile>, Vec<engine::SettingsGroup>) {
    let mut files = Vec::new();
    let mut groups = Vec::new();
    for t in things {
        if let Some(f) = copy_file(*t) {
            files.push(f);
        } else if let Some(g) = t.as_group() {
            groups.push(g);
        }
    }
    (files, groups)
}

/// The core's error code as the interface knows it. Codes the interface shows through
/// other screens become `unknown`, with the core's name in the detail.
pub fn error_code(c: CoreCode) -> (ErrorCode, Option<String>) {
    let same = |e| (e, None);
    match c {
        CoreCode::FileInUse => same(ErrorCode::FileInUse),
        CoreCode::AccessDenied => same(ErrorCode::AccessDenied),
        CoreCode::ProgramFilesNoPermission => same(ErrorCode::ProgramFilesNoPermission),
        CoreCode::RansomwareProtection => same(ErrorCode::RansomwareProtection),
        CoreCode::NotEnoughSpace => same(ErrorCode::NotEnoughSpace),
        CoreCode::GameRunning => same(ErrorCode::GameRunning),
        CoreCode::OtherWindow => same(ErrorCode::OtherWindow),
        CoreCode::Busy => same(ErrorCode::Busy),
        // R5-1: an account refused because a file was locked after the review.
        CoreCode::PlanChanged => same(ErrorCode::PlanChanged),
        CoreCode::Unknown => same(ErrorCode::Unknown),
        other => (
            ErrorCode::Unknown,
            Some(serde_json::to_value(other).map_or_else(
                |_| format!("{other:?}"),
                |v| v.as_str().unwrap_or_default().to_string(),
            )),
        ),
    }
}

/// A UI error from a core code and a detail for the report.
pub fn ui_error(c: CoreCode, detail: impl Into<String>) -> UiError {
    let (code, name) = error_code(c);
    let detail = detail.into();
    UiError::new(
        code,
        match name {
            Some(n) => format!("{n}: {detail}"),
            None => detail,
        },
    )
}

pub fn engine_error(e: &engine::EngineError) -> UiError {
    let mut u = ui_error(e.code(), e.to_string());
    match e {
        engine::EngineError::InUse { cause, .. } => in_use(&mut u, cause),
        engine::EngineError::MainChanged { .. } => u.code = ErrorCode::PlanChanged,
        engine::EngineError::NeedsAttention { attention } => {
            u.detail = Some(attention.help.clone());
        }
        _ => {}
    }
    u
}

/// The engine's attention record in the contract's shape.
pub fn attention(a: &engine::Attention) -> Attention {
    use engine::AttentionKind as K;
    let kind = match &a.kind {
        K::SettingsInTwoPlaces => AttentionKind::SettingsInTwoPlaces,
        K::CopiedFile { file } => AttentionKind::CopiedFile { file: file.clone() },
        K::UnexpectedTempItem => AttentionKind::UnexpectedTempItem,
        K::OldLinkGone => AttentionKind::OldLinkGone,
        K::Changed => AttentionKind::Changed,
    };
    let id = format!(
        "attention-{}",
        &linkstone_core::restore::sha256_hex(
            format!("{}|{}", kind_name(&a.kind), a.path.display_lossy()).as_bytes()
        )[..16]
    );
    Attention {
        id,
        kind,
        account_id: a.account.as_ref().map(|p| p.display_lossy()),
        path: a.path.display_lossy(),
        other: a.other.as_ref().map(|p| p.display_lossy()),
        nothing_lost: a.nothing_lost,
        // R6-2: the card on screen is the one place the real folder names are written, so
        // a person can find the place by hand. Error details and `needsAttention` lines
        // carry the masked `help` instead.
        help: a.help_on_screen(),
    }
}

/// The serialised `kind` of an engine enum value, for the `other` fallbacks.
fn kind_name<T: serde::Serialize + std::fmt::Debug>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|j| j.get("kind").and_then(|k| k.as_str()).map(str::to_string))
        .unwrap_or_else(|| format!("{v:?}"))
}

/// PM-01's three causes (A-10) onto the interface's failure messages: named programs
/// become `fileInUse` with `program`; a held folder or an unnamed holder `fileInUse`
/// without one; no permission `accessDenied`. Anything else keeps its code.
pub fn in_use(e: &mut UiError, cause: &engine::InUseCause) {
    use engine::InUseCause as C;
    match cause {
        C::ProgramsHaveFilesOpen { programs } => {
            e.code = ErrorCode::FileInUse;
            if !programs.is_empty() {
                e.program = Some(programs.join(", ").into());
            }
        }
        C::ItemHeld | C::HeldUnnamed => e.code = ErrorCode::FileInUse,
        C::NoPermission => e.code = ErrorCode::AccessDenied,
        // macOS: a Locked item or a system flag is a refusal the interface words as "no
        // permission", with the cause first in the detail so it can say which.
        C::Locked | C::SystemProtected => {
            e.code = ErrorCode::AccessDenied;
            let name = kind_name(cause);
            e.detail = Some(match e.detail.take() {
                Some(d) => format!("{name}: {d}"),
                None => name,
            });
        }
        // macOS privacy protection: worded as the Windows ransomware-protection case.
        C::PrivacyProtected => e.code = ErrorCode::RansomwareProtection,
        C::Unknown => {}
    }
}

/// The contract's progress event for one of the engine's, for version `version`.
pub fn progress(version: &str, e: &engine::ProgressEvent) -> Option<ProgressEvent> {
    use engine::AccountStep as S;
    let v = || version.to_string();
    Some(match e {
        engine::ProgressEvent::Started { total_accounts } => ProgressEvent::Started {
            total_accounts: *total_accounts,
        },
        engine::ProgressEvent::Account { account, step } => {
            let account_id = account.0.clone();
            let step = match step {
                S::Waiting => AccountStep::Waiting,
                S::SavingBackup => AccountStep::BackingUp,
                S::Linking => AccountStep::Linking,
                S::Checking => AccountStep::Checking,
                S::PuttingBack => AccountStep::BringingBack,
                S::Done => return Some(ProgressEvent::AccountDone { account_id }),
                S::Failed { code, rolled_back } => {
                    return Some(ProgressEvent::AccountFailed {
                        account_id,
                        error: ui_error(*code, "see the result for details"),
                        rolled_back: *rolled_back,
                    });
                }
                // A step a newer engine adds: shown as linking.
                #[allow(unreachable_patterns)]
                _ => AccountStep::Linking,
            };
            ProgressEvent::AccountStep { account_id, step }
        }
        engine::ProgressEvent::WaitingForGame => ProgressEvent::BlockedByGame { version_id: v() },
        engine::ProgressEvent::GameClosed => ProgressEvent::Unblocked { version_id: v() },
        engine::ProgressEvent::Finished { done, failed, .. } => ProgressEvent::Finished {
            done: *done,
            failed: *failed,
        },
        // An event a newer engine adds: not shown.
        #[allow(unreachable_patterns)]
        _ => return None,
    })
}

/// The contract's plan notes for `account`. `take_over`: the user chose "Let Linkstone
/// manage this" for it; `different_login`: it is on another Battle.net login.
pub fn plan_notes(
    account: &str,
    notes: &[ENote],
    take_over: bool,
    different_login: bool,
) -> Vec<PlanNote> {
    let mut out = Vec::new();
    if different_login {
        out.push(PlanNote::DifferentLogin);
    }
    for n in notes {
        let p = note(account, n);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    if take_over && !out.contains(&PlanNote::TakesOverOtherTool) {
        out.push(PlanNote::TakesOverOtherTool);
    }
    out
}

/// One engine note about `account` in the contract's shape. Every kind has its own (the
/// match has no catch-all: a note the engine adds does not build until it is given one).
/// `other` is left only for a note about a file the interface has no name for (the
/// game options and chat files, which are copied as settings groups instead).
pub fn note(account: &str, n: &ENote) -> PlanNote {
    use PlanNote as P;
    let account_id = || account.to_string();
    match n {
        ENote::AlreadyLinked => P::AlreadyLinked,
        ENote::NewerThanMain {
            file,
            main_count,
            own_count,
        } => match file_thing(*file) {
            Some(thing) => P::ChangedMoreRecently {
                thing,
                main_count: *main_count,
                own_count: *own_count,
            },
            None => P::Other { name: kind_name(n) },
        },
        ENote::StrayFile => P::UnexpectedFile,
        ENote::MainFileMissing { file } => match file_thing(*file) {
            Some(thing) => P::MainFileMissing { thing },
            None => P::Other { name: kind_name(n) },
        },
        ENote::MainFileEmpty { file } => match file_thing(*file) {
            Some(thing) => P::MainFileEmpty { thing },
            None => P::Other { name: kind_name(n) },
        },
        ENote::ReadOnlySkipped { file } => match file_thing(*file) {
            Some(thing) => P::ReadOnly { thing },
            None => P::Other { name: kind_name(n) },
        },
        ENote::SavedWhileSharingOff => P::SavedWhileUnlinked,
        ENote::EmptyFolder => P::EmptyFolder,
        ENote::CopyOfMain => P::CopyOfMain,
        ENote::OlderBackups { count } => P::OlderBackups { count: *count },
        ENote::SharedWithAccount { account, chain } => P::SharedWithAccount {
            account_id: account.as_ref().map(|a| a.0.clone()),
            chain: *chain,
        },
        ENote::SharedOutside => P::SharedOutside,
        ENote::Broken { code } => P::Broken { os_error: *code },
        ENote::CharactersKeepOwn { count } => P::CharactersKeepOwn { count: *count },
        ENote::LinksInsideSkipped { count } => P::LinksInsideSkipped { count: *count },
        ENote::LinksInside => P::LinksInside,
        ENote::TargetNotAFile { file } => match file_thing(*file) {
            Some(thing) => P::TargetNotAFile { thing },
            None => P::Other { name: kind_name(n) },
        },
        ENote::NotLinked => P::NotLinked,
        ENote::AccountFolderIsLink => P::AccountFolderIsLink,
        ENote::BackupMissing => P::BackupMissing,
        ENote::BackupPartial { have, total } => P::BackupPartial {
            have: *have,
            total: *total,
        },
        ENote::LinkTargetGone => P::LinkTargetGone,
        ENote::IsMain => P::IsMain,
        ENote::NothingCopied => P::NothingCopied,
        ENote::UsedByOthers { count } => P::UsedByOthers { count: *count },
        ENote::CaseSensitiveFolder => P::CaseSensitiveFolder,
        ENote::ResetByGameUpdate => P::ResetByGameUpdate,
        ENote::LinksInsideKept { count } => P::LinksInsideKept { count: *count },
        ENote::LinkTargetNotAFolder { target } => P::LinkTargetNotAFolder {
            target: target.clone(),
        },
        ENote::LinkNotRecreated => P::LinkNotRecreated,
        ENote::BackupHoldsLinks => P::BackupHoldsLinks {
            account_id: account_id(),
        },
        ENote::BackupDamaged => P::BackupDamaged {
            account_id: account_id(),
        },
        ENote::SameFolderAsAnother => P::SameFolderAsAnother,
        ENote::CopyHeldBack { file, reason } => match file_thing(*file) {
            Some(thing) => P::HeldBack {
                thing,
                reason: held_back(*reason),
            },
            None => P::Other { name: kind_name(n) },
        },
        ENote::SettingsHeldBack { group, reason } => P::HeldBack {
            thing: LinkThing::group(*group),
            reason: held_back(*reason),
        },
        ENote::SettingsFileRefused { on_main, reason } => P::SettingsFileRefused {
            on_main: *on_main,
            reason: serde_json::to_value(reason)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_else(|| format!("{reason:?}")),
        },
    }
}

fn held_back(r: engine::HeldBack) -> HeldBackReason {
    match r {
        engine::HeldBack::MainLooksReset => HeldBackReason::MainLooksReset,
        engine::HeldBack::MainHasFarLess => HeldBackReason::MainHasFarLess,
    }
}

pub fn losses(l: &[Loss]) -> Vec<LinkThing> {
    let mut v: Vec<LinkThing> = l.iter().filter_map(|x| thing(*x)).collect();
    v.sort();
    v.dedup();
    v
}

/// One review row from the engine's account plan.
pub fn account_plan(
    p: &engine::AccountPlan,
    include: bool,
    left_out: Option<StatusReasonView>,
    take_over: bool,
    different_login: bool,
) -> AccountPlan {
    AccountPlan {
        account_id: p.account.0.clone(),
        include,
        already_linked: p.change == engine::Change::AlreadyLinked,
        loses: {
            let mut l = losses(&p.loses);
            l.extend(p.loses_settings.iter().map(|g| LinkThing::group(*g)));
            l.sort();
            l.dedup();
            l
        },
        notes: plan_notes(&p.account.0, &p.notes, take_over, different_login),
        left_out_reason: if include { None } else { left_out },
        setting_changes: (!p.settings.is_empty()).then(|| {
            p.settings
                .iter()
                .map(|c| SettingChange {
                    group: LinkThing::group(c.group),
                    changed: c.changes.changed.len() as u32,
                    added: c.changes.added.len() as u32,
                    removed: c.changes.removed.len() as u32,
                })
                .collect()
        }),
        main_has_far_less: None,
    }
}

/// Why a row starts in "Not linking", from the evaluation's reason.
pub fn left_out_reason(r: Option<Reason>) -> StatusReasonView {
    r.and_then(StatusReasonView::from_reason)
        .filter(|r| {
            matches!(
                r,
                StatusReasonView::TurnedOff
                    | StatusReasonView::DifferentLogin
                    | StatusReasonView::NotPlayedForAYear
                    | StatusReasonView::SetUpByAnotherTool
                    | StatusReasonView::ManagedByAnotherProgram
                    | StatusReasonView::OutsideFolder
            )
        })
        .unwrap_or(StatusReasonView::TurnedOff)
}

/// The questions the interface asks, each once.
pub fn questions(q: &[EQuestion]) -> Vec<PlanQuestion> {
    let mut out = Vec::new();
    for x in q {
        if let Some(p) = question(x)
            && !out.contains(&p)
        {
            out.push(p);
        }
    }
    out
}

/// One engine question in the contract's shape. The match has no catch-all, so a
/// question the engine adds does not build until it is placed here. `None` only for:
/// - `TakeOver`: asked elsewhere, through the version card's `outsideFolder` question and
///   the row's `sharedOutside` note; answered by `BuildPlanRequest.takeOver`. Not
///   blocking: unanswered, that account is left as it is.
/// - a guard question about a file the interface has no name for (never raised: those
///   files are copied as settings groups).
pub fn question(q: &EQuestion) -> Option<PlanQuestion> {
    Some(match q {
        EQuestion::Winner { new_main } => PlanQuestion::WhichSettingsWin {
            new_main: new_main.0.clone(),
        },
        // The engine asks only about files the request did not agree to replace, so every
        // read-only file left alone stays listed.
        EQuestion::ReplaceReadOnly { account, file } => PlanQuestion::ReplaceReadOnly {
            account_id: account.0.clone(),
            thing: file_thing(*file)?,
        },
        EQuestion::TakeOver { .. } => return None,
        EQuestion::AcceptPartial { have, total } => PlanQuestion::BackupPartial {
            have: *have,
            total: *total,
        },
        EQuestion::OthersUseAnotherMain { account, count } => PlanQuestion::OthersUseAnotherMain {
            account_id: account.0.clone(),
            count: *count,
        },
        EQuestion::LinkRecordDamaged { account } => PlanQuestion::ChangedLinks {
            account_id: account.0.clone(),
            reason: ChangedLinksReason::RecordDamaged,
        },
        EQuestion::OldLinkLeadsIntoGame { account } => PlanQuestion::ChangedLinks {
            account_id: account.0.clone(),
            reason: ChangedLinksReason::LeadsIntoGame,
        },
        // Asked only while the thing is left out: each one names a thing this plan
        // leaves out right now.
        EQuestion::MainLooksReset { thing, before, now } => PlanQuestion::MainLooksReset {
            thing: file_thing(*thing)?,
            before: *before,
            now: *now,
            compared_with: None,
        },
        EQuestion::SettingsLookReset { group, before, now } => PlanQuestion::MainLooksReset {
            thing: LinkThing::group(*group),
            before: *before,
            now: *now,
            compared_with: None,
        },
        // The first-copy guard: left out only for the accounts that trip it.
        EQuestion::MainHasFarLess {
            thing,
            account,
            theirs,
            main,
        } => PlanQuestion::MainLooksReset {
            thing: file_thing(*thing)?,
            before: *theirs,
            now: *main,
            compared_with: Some(account.0.clone()),
        },
        EQuestion::SettingsMissingOnMain {
            group,
            account,
            theirs,
        } => PlanQuestion::MainLooksReset {
            thing: LinkThing::group(*group),
            before: *theirs,
            now: 0,
            compared_with: Some(account.0.clone()),
        },
    })
}

/// The kinds of the plan's blocking questions still unanswered, each once.
pub fn unanswered(q: &[EQuestion]) -> Vec<QuestionKind> {
    let mut out = Vec::new();
    for x in q.iter().filter(|x| x.blocking()) {
        // Every blocking question has a contract shape (see `question`'s tests).
        if let Some(k) = question(x).map(|p| p.kind())
            && !out.contains(&k)
        {
            out.push(k);
        }
    }
    out
}

/// `questionsUnanswered` for a plan that cannot run until a question is answered; `None`
/// when every blocking question is answered.
pub fn unanswered_error(q: &[EQuestion]) -> Option<UiError> {
    let kinds = unanswered(q);
    if kinds.is_empty() {
        return None;
    }
    let names: Vec<String> = kinds
        .iter()
        .map(|k| {
            serde_json::to_value(k)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default()
        })
        .collect();
    let mut e = UiError::new(
        ErrorCode::QuestionsUnanswered,
        format!("answer first: {}", names.join(", ")),
    );
    e.unanswered = Some(Box::new(kinds));
    Some(e)
}

/// Per account, the things left out of this plan because the main has far less than the
/// account (from the first-copy guard questions).
pub fn far_less(q: &[EQuestion]) -> Vec<(AccountId, LinkThing)> {
    q.iter()
        .filter_map(|q| match q {
            EQuestion::MainHasFarLess { thing, account, .. } => {
                Some((account.clone(), file_thing(*thing)?))
            }
            EQuestion::SettingsMissingOnMain { group, account, .. } => {
                Some((account.clone(), LinkThing::group(*group)))
            }
            _ => None,
        })
        .collect()
}

/// The contract's blockers for the engine's, with the drive for space messages. The
/// engine's own refusals have no contract blocker: they come back as an error naming them.
pub fn blockers(b: &[engine::Blocker], drive: &str) -> Result<Vec<BlockerView>, UiError> {
    let mut out = Vec::new();
    for x in b {
        let v = match x {
            engine::Blocker::GameRunning => BlockerView::GameRunning,
            engine::Blocker::UnsupportedDrive => BlockerView::UnsupportedDrive,
            engine::Blocker::CloudFolder => BlockerView::CloudFolder,
            engine::Blocker::NotEnoughSpace { needed, free } => BlockerView::NotEnoughSpace {
                drive: drive.to_string(),
                needed_bytes: *needed,
                free_bytes: *free,
            },
            engine::Blocker::RestorePointsMoved => BlockerView::RestorePointsMoved,
            engine::Blocker::OtherWindow => BlockerView::OtherWindow,
            engine::Blocker::MovedByAnotherTool => BlockerView::MovedByAnotherTool,
            engine::Blocker::MainChanged { .. } => {
                return Err(UiError::new(
                    ErrorCode::PlanChanged,
                    "the main the install records has changed; build the plan again",
                ));
            }
            engine::Blocker::MainChangedSince => {
                return Err(UiError::new(
                    ErrorCode::MainChangedSince,
                    "Change the main back first",
                ));
            }
            engine::Blocker::MainNotChosen
            | engine::Blocker::MainMissing
            | engine::Blocker::MainIsLink { .. } => {
                return Err(UiError::new(ErrorCode::MainNotUsable, blocker_name(x)));
            }
            engine::Blocker::NewMainNeedsFixing => {
                return Err(UiError::new(
                    ErrorCode::NewMainNeedsFixing,
                    "the new main's settings folder needs fixing first",
                ));
            }
            engine::Blocker::BackupMissing => {
                return Err(UiError::new(
                    ErrorCode::BackupMissing,
                    "nothing of this restore point is left",
                ));
            }
            engine::Blocker::NotUndoable => {
                return Err(UiError::new(
                    ErrorCode::NotUndoable,
                    "this cannot be brought back from here",
                ));
            }
            engine::Blocker::RecoveryNeeded | engine::Blocker::LookOnly { .. } => {
                return Err(UiError::new(ErrorCode::LookOnly, blocker_name(x)));
            }
        };
        if !out.contains(&v) {
            out.push(v);
        }
    }
    Ok(out)
}

fn blocker_name(b: &engine::Blocker) -> String {
    serde_json::to_string(b).unwrap_or_else(|_| format!("{b:?}"))
}

/// Finished-screen notes from the plan rows of the accounts that were done.
pub fn finish_notes(plan: &engine::Plan, done: &[AccountId]) -> Vec<FinishNote> {
    let mut out = Vec::new();
    for a in plan.accounts.iter().filter(|a| done.contains(&a.account)) {
        for n in &a.notes {
            let f = match n {
                ENote::MainFileMissing {
                    file: engine::CopyFile::Macros,
                } => FinishNote::MainHasNoMacros,
                ENote::MainFileEmpty { file } => match file_thing(*file) {
                    Some(thing) => FinishNote::MainFileEmpty { thing },
                    None => continue,
                },
                ENote::CharactersKeepOwn { count } => {
                    FinishNote::CharacterKeybinds { count: *count }
                }
                ENote::LinkNotRecreated => FinishNote::LinkNotRecreated {
                    account_id: a.account.0.clone(),
                },
                _ => continue,
            };
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

/// The accounts a plan changes (not the main, not "nothing to do", not left out).
pub fn changed_accounts(plan: &engine::Plan) -> BTreeSet<AccountId> {
    plan.accounts
        .iter()
        .filter(|a| {
            !matches!(
                a.change,
                engine::Change::Main
                    | engine::Change::Nothing
                    | engine::Change::AlreadyLinked
                    | engine::Change::NotIncluded { .. }
            )
        })
        .map(|a| a.account.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_use_causes_map_to_the_interface_messages() {
        use engine::InUseCause as C;
        let base = || UiError::unknown("x");
        let mut e = base();
        in_use(
            &mut e,
            &C::ProgramsHaveFilesOpen {
                programs: vec!["CurseForge".into()],
            },
        );
        assert_eq!(
            (e.code, e.program.as_deref()),
            (ErrorCode::FileInUse, Some("CurseForge"))
        );
        let mut e = base();
        in_use(&mut e, &C::ItemHeld);
        assert_eq!((e.code, e.program), (ErrorCode::FileInUse, None));
        let mut e = base();
        in_use(&mut e, &C::HeldUnnamed);
        assert_eq!(e.code, ErrorCode::FileInUse);
        let mut e = base();
        in_use(&mut e, &C::NoPermission);
        assert_eq!(e.code, ErrorCode::AccessDenied);
    }

    #[test]
    fn core_codes_the_interface_does_not_know_become_unknown_with_a_name() {
        let (c, name) = error_code(CoreCode::HistoryDamaged);
        assert_eq!(c, ErrorCode::Unknown);
        assert_eq!(name.as_deref(), Some("historyDamaged"));
        assert_eq!(error_code(CoreCode::Busy).0, ErrorCode::Busy);
    }

    /// R5-1: a file locked after the review fails its account with `planChanged`, the
    /// detail naming the file inside the version folder.
    #[test]
    fn a_file_locked_since_the_plan_is_plan_changed() {
        assert_eq!(
            error_code(CoreCode::PlanChanged),
            (ErrorCode::PlanChanged, None)
        );
        // As the engine builds it (`steps::locked_since_plan_error`): the path inside the
        // version folder, masked (R6-2).
        let e = engine_error(&engine::EngineError::LockedSincePlan {
            file: linkstone_core::model::EncodedPath::new("WTF/Account/100#2/bindings-cache.wtf")
                .display_shown(),
        });
        assert_eq!(e.code, ErrorCode::PlanChanged);
        let shown =
            ["WTF", "Account", "*", "bindings-cache.wtf"].join(std::path::MAIN_SEPARATOR_STR);
        let d = e.detail.as_deref().unwrap();
        assert!(
            d.starts_with(&format!("{shown} was made read-only")),
            "{e:?}"
        );
        assert!(!d.contains("100#2"), "{d}");
    }
}

#[cfg(test)]
mod revision_tests {
    use super::*;

    fn mapped(cause: engine::InUseCause) -> UiError {
        let mut e = UiError::unknown("moving WoW2's settings");
        in_use(&mut e, &cause);
        e
    }

    #[test]
    fn locked_is_no_permission_and_names_the_cause() {
        let e = mapped(engine::InUseCause::Locked);
        assert_eq!(e.code, ErrorCode::AccessDenied);
        assert!(
            e.detail.as_deref().unwrap().starts_with("locked: "),
            "{e:?}"
        );
    }

    #[test]
    fn system_protected_is_no_permission_and_names_the_cause() {
        let e = mapped(engine::InUseCause::SystemProtected);
        assert_eq!(e.code, ErrorCode::AccessDenied);
        assert!(
            e.detail
                .as_deref()
                .unwrap()
                .starts_with("systemProtected: "),
            "{e:?}"
        );
    }

    #[test]
    fn privacy_protected_is_worded_as_ransomware_protection() {
        let e = mapped(engine::InUseCause::PrivacyProtected);
        assert_eq!(e.code, ErrorCode::RansomwareProtection);
    }

    #[test]
    fn link_not_recreated_has_its_own_note() {
        assert_eq!(
            note("1#2", &ENote::LinkNotRecreated),
            PlanNote::LinkNotRecreated
        );
    }

    #[test]
    fn attention_items_carry_a_stable_id_and_their_place() {
        let a = engine::Attention::new(
            engine::AttentionKind::UnexpectedTempItem,
            &linkstone_core::model::EncodedPath::new("WTF/Account/1#2/.linkstone-tmp"),
            None,
        );
        let x = attention(&a);
        assert_eq!(x.kind, AttentionKind::UnexpectedTempItem);
        assert_eq!(x.path, "WTF/Account/1#2/.linkstone-tmp");
        assert_eq!(x.id, attention(&a).id);
        assert!(x.id.starts_with("attention-"));
    }

    /// R6-2: the card on screen carries the real place; the error detail (and so "Copy
    /// report") carries it masked; neither says "share".
    #[test]
    fn attention_help_is_masked_everywhere_but_the_card() {
        for kind in [
            engine::AttentionKind::SettingsInTwoPlaces,
            engine::AttentionKind::CopiedFile {
                file: "bindings-cache.wtf".into(),
            },
            engine::AttentionKind::UnexpectedTempItem,
            engine::AttentionKind::OldLinkGone,
            engine::AttentionKind::Changed,
        ] {
            let a = engine::Attention::new(
                kind,
                &linkstone_core::model::EncodedPath::new("WTF/Account/1#2/SavedVariables"),
                Some(&linkstone_core::model::EncodedPath::new(
                    "Linkstone/restore-points/x/files/WTF/Account/1#2/SavedVariables",
                )),
            );
            assert!(attention(&a).help.contains("1#2"), "{}", attention(&a).help);
            let detail = engine_error(&engine::EngineError::NeedsAttention {
                attention: Box::new(a.clone()),
            })
            .detail
            .unwrap();
            for text in [&a.help, &detail] {
                assert!(!text.contains("1#2"), "{text}");
                assert!(text.contains('*'), "{text}");
            }
            for text in [&a.help, &attention(&a).help] {
                assert!(!text.to_lowercase().contains("shar"), "{text}");
            }
        }
    }

    #[test]
    fn first_copy_guard_questions_map_to_main_looks_reset() {
        let far = EQuestion::MainHasFarLess {
            thing: engine::CopyFile::Keybinds,
            account: AccountId("1#2".into()),
            theirs: 120,
            main: 3,
        };
        assert_eq!(
            questions(&[far]),
            [PlanQuestion::MainLooksReset {
                thing: LinkThing::Keybinds,
                before: 120,
                now: 3,
                compared_with: Some("1#2".into()),
            }]
        );
        let missing = EQuestion::SettingsMissingOnMain {
            group: engine::SettingsGroup::Camera,
            account: AccountId("1#2".into()),
            theirs: 9,
        };
        assert_eq!(
            questions(&[missing]),
            [PlanQuestion::MainLooksReset {
                thing: LinkThing::Camera,
                before: 9,
                now: 0,
                compared_with: Some("1#2".into()),
            }]
        );
    }
}

/// "No variant dropped": every variant of the engine's `Question`, `Note`, `Blocker`,
/// `AttentionKind`, `Action` and `InUseCause` reaches the user in a shape of its own, or
/// is listed with why it needs none. Each `route_*` below is an exhaustive match with no
/// catch-all, so a variant the engine adds stops the tests from compiling until it is
/// placed; each `*_samples` then has one value per variant, checked against the route.
/// When a route fails to compile: add the arm, add a sample, give the variant a shape.
#[cfg(test)]
mod no_variant_dropped {
    use super::*;
    use engine::{Action, AttentionKind as K, Blocker as B, CopyFile as F, InUseCause as C};
    use serde_json::json;

    /// Where a variant reaches the user.
    #[derive(Debug, PartialEq)]
    enum Route {
        /// Its own contract shape (a question, note, error code, attention kind...).
        Own,
        /// Reaches the user another way, or truly cannot: the reason says which.
        Elsewhere(&'static str),
    }

    fn acc() -> AccountId {
        AccountId("1#2".into())
    }

    fn of<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> T {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"))
    }

    // ---- Question

    fn route_question(q: &EQuestion) -> Route {
        use EQuestion as Q;
        match q {
            Q::Winner { .. }
            | Q::ReplaceReadOnly { .. }
            | Q::AcceptPartial { .. }
            | Q::OthersUseAnotherMain { .. }
            | Q::LinkRecordDamaged { .. }
            | Q::OldLinkLeadsIntoGame { .. }
            | Q::MainLooksReset { .. }
            | Q::SettingsLookReset { .. }
            | Q::MainHasFarLess { .. }
            | Q::SettingsMissingOnMain { .. } => Route::Own,
            // Asked elsewhere: the version card's `outsideFolder` question and the row's
            // `sharedOutside` note; answered by `takeOver`. Never blocking.
            Q::TakeOver { .. } => Route::Elsewhere("version card outsideFolder + takeOver"),
        }
    }

    fn question_samples() -> Vec<EQuestion> {
        use EQuestion as Q;
        vec![
            Q::TakeOver { account: acc() },
            Q::ReplaceReadOnly {
                account: acc(),
                file: F::Keybinds,
            },
            Q::Winner { new_main: acc() },
            Q::AcceptPartial { have: 3, total: 5 },
            Q::OthersUseAnotherMain {
                account: acc(),
                count: 2,
            },
            Q::LinkRecordDamaged { account: acc() },
            Q::OldLinkLeadsIntoGame { account: acc() },
            Q::MainLooksReset {
                thing: F::Macros,
                before: 40,
                now: 0,
            },
            Q::SettingsLookReset {
                group: engine::SettingsGroup::Nameplates,
                before: 12,
                now: 0,
            },
            Q::MainHasFarLess {
                thing: F::HudLayout,
                account: acc(),
                theirs: 900,
                main: 10,
            },
            Q::SettingsMissingOnMain {
                group: engine::SettingsGroup::ChatOptions,
                account: acc(),
                theirs: 4,
            },
        ]
    }

    #[test]
    fn every_question_has_a_shape_or_is_asked_elsewhere() {
        let samples = question_samples();
        for q in &samples {
            let shape = question(q);
            match route_question(q) {
                Route::Own => assert!(shape.is_some(), "{q:?} has no shape"),
                Route::Elsewhere(_) => {
                    assert!(shape.is_none(), "{q:?}");
                    assert!(
                        !q.blocking(),
                        "a blocking question cannot be asked elsewhere"
                    );
                }
            }
        }
        // Every blocking one is named by the typed refusal.
        let blocking: Vec<_> = samples.iter().filter(|q| q.blocking()).cloned().collect();
        assert_eq!(blocking.len(), 5);
        assert_eq!(
            unanswered(&blocking),
            [
                QuestionKind::WhichSettingsWin,
                QuestionKind::BackupPartial,
                QuestionKind::OthersUseAnotherMain,
                QuestionKind::ChangedLinks,
            ]
        );
        let e = unanswered_error(&blocking).unwrap();
        assert_eq!(e.code, ErrorCode::QuestionsUnanswered);
        assert_eq!(
            serde_json::to_value(&e).unwrap()["unanswered"],
            json!([
                "whichSettingsWin",
                "backupPartial",
                "othersUseAnotherMain",
                "changedLinks"
            ])
        );
        // Not blocking: no refusal.
        let open: Vec<_> = samples.iter().filter(|q| !q.blocking()).cloned().collect();
        assert!(unanswered_error(&open).is_none());
    }

    #[test]
    fn the_blocking_questions_have_their_contract_shapes() {
        let shapes: Vec<_> = question_samples()
            .iter()
            .filter(|q| q.blocking())
            .filter_map(question)
            .map(|p| serde_json::to_value(p).unwrap())
            .collect();
        assert_eq!(
            shapes,
            [
                json!({"kind": "whichSettingsWin", "newMain": "1#2"}),
                json!({"kind": "backupPartial", "have": 3, "total": 5}),
                json!({"kind": "othersUseAnotherMain", "accountId": "1#2", "count": 2}),
                json!({"kind": "changedLinks", "accountId": "1#2", "reason": "recordDamaged"}),
                json!({"kind": "changedLinks", "accountId": "1#2", "reason": "leadsIntoGame"}),
            ]
        );
    }

    // ---- Note

    fn route_note(n: &ENote) -> Route {
        use ENote as N;
        match n {
            N::AlreadyLinked
            | N::NewerThanMain { .. }
            | N::StrayFile
            | N::MainFileMissing { .. }
            | N::MainFileEmpty { .. }
            | N::ReadOnlySkipped { .. }
            | N::SavedWhileSharingOff
            | N::EmptyFolder
            | N::CopyOfMain
            | N::OlderBackups { .. }
            | N::SharedWithAccount { .. }
            | N::SharedOutside
            | N::Broken { .. }
            | N::CharactersKeepOwn { .. }
            | N::LinksInsideSkipped { .. }
            | N::LinksInside
            | N::TargetNotAFile { .. }
            | N::NotLinked
            | N::AccountFolderIsLink
            | N::BackupMissing
            | N::BackupPartial { .. }
            | N::LinkTargetGone
            | N::IsMain
            | N::NothingCopied
            | N::UsedByOthers { .. }
            | N::CaseSensitiveFolder
            | N::ResetByGameUpdate
            | N::LinksInsideKept { .. }
            | N::LinkTargetNotAFolder { .. }
            | N::LinkNotRecreated
            | N::BackupHoldsLinks
            | N::BackupDamaged
            | N::SameFolderAsAnother
            | N::CopyHeldBack { .. }
            | N::SettingsHeldBack { .. }
            | N::SettingsFileRefused { .. } => Route::Own,
        }
    }

    fn note_samples() -> Vec<ENote> {
        [
            json!({"kind": "alreadyLinked"}),
            json!({"kind": "newerThanMain", "file": "keybinds"}),
            json!({"kind": "strayFile"}),
            json!({"kind": "mainFileMissing", "file": "macros"}),
            json!({"kind": "mainFileEmpty", "file": "hudLayout"}),
            json!({"kind": "readOnlySkipped", "file": "keybinds"}),
            json!({"kind": "savedWhileSharingOff"}),
            json!({"kind": "emptyFolder"}),
            json!({"kind": "copyOfMain"}),
            json!({"kind": "olderBackups", "count": 2}),
            json!({"kind": "sharedWithAccount", "account": "1#3", "chain": false}),
            json!({"kind": "sharedOutside"}),
            json!({"kind": "broken", "code": 2}),
            json!({"kind": "charactersKeepOwn", "count": 1}),
            json!({"kind": "linksInsideSkipped", "count": 1}),
            json!({"kind": "linksInside"}),
            json!({"kind": "targetNotAFile", "file": "macros"}),
            json!({"kind": "notLinked"}),
            json!({"kind": "accountFolderIsLink"}),
            json!({"kind": "backupMissing"}),
            json!({"kind": "backupPartial", "have": 1, "total": 2}),
            json!({"kind": "linkTargetGone"}),
            json!({"kind": "isMain"}),
            json!({"kind": "nothingCopied"}),
            json!({"kind": "usedByOthers", "count": 2}),
            json!({"kind": "caseSensitiveFolder"}),
            json!({"kind": "resetByGameUpdate"}),
            json!({"kind": "linksInsideKept", "count": 1}),
            json!({"kind": "linkTargetNotAFolder", "target": "C:/x.txt"}),
            json!({"kind": "linkNotRecreated"}),
            json!({"kind": "backupHoldsLinks"}),
            json!({"kind": "backupDamaged"}),
            json!({"kind": "sameFolderAsAnother"}),
            json!({"kind": "copyHeldBack", "file": "keybinds", "reason": "mainHasFarLess"}),
            json!({"kind": "settingsHeldBack", "group": "camera", "reason": "mainLooksReset"}),
            json!({"kind": "settingsFileRefused", "on_main": true, "reason": "tooLarge"}),
        ]
        .into_iter()
        .map(of)
        .collect()
    }

    #[test]
    fn every_note_has_a_kind_of_its_own() {
        let samples = note_samples();
        assert_eq!(samples.len(), 36, "one sample per Note variant");
        for n in &samples {
            assert_eq!(route_note(n), Route::Own);
            let p = note("1#2", n);
            assert!(!matches!(p, PlanNote::Other { .. }), "{n:?} fell to other");
        }
        let j = |n: serde_json::Value| serde_json::to_value(note("1#2", &of(n))).unwrap();
        assert_eq!(
            j(json!({"kind": "backupHoldsLinks"})),
            json!({"kind": "backupHoldsLinks", "accountId": "1#2"})
        );
        assert_eq!(
            j(json!({"kind": "backupDamaged"})),
            json!({"kind": "backupDamaged", "accountId": "1#2"})
        );
        assert_eq!(
            j(json!({"kind": "sharedWithAccount", "account": "1#3", "chain": true})),
            json!({"kind": "sharedWithAccount", "accountId": "1#3", "chain": true})
        );
        assert_eq!(
            j(json!({"kind": "broken", "code": 5})),
            json!({"kind": "broken", "osError": 5})
        );
        // CP-03: the old shape (no counts) still reads; counts go out when known.
        assert_eq!(
            j(json!({"kind": "newerThanMain", "file": "keybinds"})),
            json!({"kind": "changedMoreRecently", "thing": "keybinds"})
        );
        assert_eq!(
            j(json!({"kind": "newerThanMain", "file": "macros", "main_count": 4, "own_count": 7})),
            json!({"kind": "changedMoreRecently", "thing": "macros", "mainCount": 4, "ownCount": 7})
        );
        assert_eq!(
            j(
                json!({"kind": "newerThanMain", "file": "keybinds", "main_count": 4, "own_count": null})
            ),
            json!({"kind": "changedMoreRecently", "thing": "keybinds", "mainCount": 4})
        );
        assert_eq!(
            j(
                json!({"kind": "settingsFileRefused", "on_main": false, "reason": "composedCheckFailed"})
            ),
            json!({"kind": "settingsFileRefused", "onMain": false, "reason": "composedCheckFailed"})
        );
        assert_eq!(
            j(json!({"kind": "copyHeldBack", "file": "macros", "reason": "mainLooksReset"})),
            json!({"kind": "heldBack", "thing": "macros", "reason": "mainLooksReset"})
        );
    }

    // ---- Blocker

    fn route_blocker(b: &B) -> Route {
        match b {
            B::GameRunning
            | B::UnsupportedDrive
            | B::CloudFolder
            | B::NotEnoughSpace { .. }
            | B::RestorePointsMoved
            | B::OtherWindow
            | B::MovedByAnotherTool => Route::Own,
            // Refusals: each its own error code.
            B::MainNotChosen
            | B::MainMissing
            | B::MainIsLink { .. }
            | B::RecoveryNeeded
            | B::LookOnly { .. }
            | B::BackupMissing
            | B::NewMainNeedsFixing
            | B::NotUndoable
            | B::MainChanged { .. }
            | B::MainChangedSince => Route::Own,
        }
    }

    #[test]
    fn every_blocker_is_shown_or_refused_with_its_own_code() {
        let samples: Vec<B> = [
            json!({"kind": "gameRunning"}),
            json!({"kind": "unsupportedDrive"}),
            json!({"kind": "cloudFolder"}),
            json!({"kind": "notEnoughSpace", "needed": 10, "free": 1}),
            json!({"kind": "restorePointsMoved"}),
            json!({"kind": "otherWindow"}),
            json!({"kind": "movedByAnotherTool"}),
            json!({"kind": "mainNotChosen"}),
            json!({"kind": "mainMissing"}),
            json!({"kind": "mainIsLink", "sharedWith": null}),
            json!({"kind": "recoveryNeeded"}),
            json!({"kind": "lookOnly", "code": "historyDamaged"}),
            json!({"kind": "backupMissing"}),
            json!({"kind": "newMainNeedsFixing"}),
            json!({"kind": "notUndoable"}),
            json!({"kind": "mainChanged", "main": null, "folder": null}),
            json!({"kind": "mainChangedSince"}),
        ]
        .into_iter()
        .map(of)
        .collect();
        assert_eq!(samples.len(), 17, "one sample per Blocker variant");
        for b in &samples {
            assert_eq!(route_blocker(b), Route::Own);
            match blockers(std::slice::from_ref(b), "C:") {
                Ok(v) => assert_eq!(v.len(), 1, "{b:?}"),
                Err(e) => assert_ne!(e.code, ErrorCode::Unknown, "{b:?} is an unknown error"),
            }
        }
    }

    // ---- AttentionKind

    fn route_attention(k: &K) -> Route {
        match k {
            K::SettingsInTwoPlaces
            | K::CopiedFile { .. }
            | K::UnexpectedTempItem
            | K::OldLinkGone
            | K::Changed => Route::Own,
        }
    }

    #[test]
    fn every_attention_kind_has_its_own() {
        let samples = [
            K::SettingsInTwoPlaces,
            K::CopiedFile {
                file: "bindings-cache.wtf".into(),
            },
            K::UnexpectedTempItem,
            K::OldLinkGone,
            K::Changed,
        ];
        for k in samples {
            assert_eq!(route_attention(&k), Route::Own);
            let a = engine::Attention::new(
                k.clone(),
                &linkstone_core::model::EncodedPath::new("WTF/Account/1#2/SavedVariables"),
                None,
            );
            assert!(
                !matches!(attention(&a).kind, AttentionKind::Other { .. }),
                "{k:?}"
            );
        }
    }

    // ---- Action

    /// Actions are the engine's own steps for an account. None is shown as such: the
    /// review shows the account's row (its change, what it loses, its setting changes)
    /// and the run shows progress steps. Listed so a new one is looked at.
    fn route_action(a: &Action) -> Route {
        match a {
            Action::SaveBackup
            | Action::MoveIntoBackup
            | Action::SetAsideOldLink
            | Action::Link
            | Action::Check
            | Action::RemoveOldLink
            | Action::CopyFolder
            | Action::MoveMainSettings
            | Action::BringBack
            | Action::Adopt => Route::Elsewhere("the account's row and progress steps"),
            // Shown as the row's `loses` (keybinds, macros, HUD layout).
            Action::CopyFile { .. } => Route::Elsewhere("AccountPlan.loses"),
            // Shown as the row's `settingChanges`.
            Action::CopySettings { .. } => Route::Elsewhere("AccountPlan.settingChanges"),
        }
    }

    #[test]
    fn every_action_is_placed() {
        let samples = [
            Action::SaveBackup,
            Action::MoveIntoBackup,
            Action::SetAsideOldLink,
            Action::Link,
            Action::Check,
            Action::RemoveOldLink,
            Action::CopyFile { file: F::Keybinds },
            Action::CopySettings {
                groups: vec![engine::SettingsGroup::Camera],
            },
            Action::CopyFolder,
            Action::MoveMainSettings,
            Action::BringBack,
            Action::Adopt,
        ];
        for a in &samples {
            assert!(matches!(route_action(a), Route::Elsewhere(_)));
        }
    }

    // ---- InUseCause

    fn route_cause(c: &C) -> Route {
        match c {
            C::ProgramsHaveFilesOpen { .. }
            | C::ItemHeld
            | C::HeldUnnamed
            | C::NoPermission
            | C::Locked
            | C::SystemProtected
            | C::PrivacyProtected => Route::Own,
            // Nothing more is known: the failure keeps its own code and detail.
            C::Unknown => Route::Elsewhere("keeps the failure's own code"),
        }
    }

    #[test]
    fn every_in_use_cause_has_its_message() {
        let samples = [
            C::ProgramsHaveFilesOpen {
                programs: vec!["OneDrive".into()],
            },
            C::ItemHeld,
            C::HeldUnnamed,
            C::NoPermission,
            C::Locked,
            C::SystemProtected,
            C::PrivacyProtected,
            C::Unknown,
        ];
        for c in &samples {
            let mut e = UiError::unknown("x");
            in_use(&mut e, c);
            match route_cause(c) {
                Route::Own => assert_ne!(e.code, ErrorCode::Unknown, "{c:?}"),
                Route::Elsewhere(_) => assert_eq!(e.code, ErrorCode::Unknown),
            }
        }
    }
}
