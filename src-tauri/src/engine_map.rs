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
    AccountPlan, AccountStep, Attention, AttentionKind, ErrorCode, FinishNote, LinkSet, PlanNote,
    PlanQuestion, ProgressEvent, SettingChange, UiError,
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

/// `copyResetMain` split into the engine's whole files and settings groups.
pub fn reset_answers(things: &[LinkThing]) -> (Vec<engine::CopyFile>, Vec<engine::SettingsGroup>) {
    let mut files = Vec::new();
    let mut groups = Vec::new();
    for t in things {
        match t {
            LinkThing::Keybinds => files.push(engine::CopyFile::Keybinds),
            LinkThing::Macros => files.push(engine::CopyFile::Macros),
            LinkThing::HudLayout => files.push(engine::CopyFile::HudLayout),
            other => {
                if let Some(g) = other.as_group() {
                    groups.push(g);
                }
            }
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
        #[allow(unreachable_patterns)]
        other => AttentionKind::Other {
            name: kind_name(other),
        },
    };
    Attention {
        kind,
        account_id: a.account.as_ref().map(|p| p.display_lossy()),
        path: a.path.display_lossy(),
        other: a.other.as_ref().map(|p| p.display_lossy()),
        nothing_lost: a.nothing_lost,
        help: a.help.clone(),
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
                e.program = Some(programs.join(", "));
            }
        }
        C::ItemHeld | C::HeldUnnamed => e.code = ErrorCode::FileInUse,
        C::NoPermission => e.code = ErrorCode::AccessDenied,
        // Causes a newer engine adds, by name: a lock or system protection is a refusal
        // the interface words as "no permission"; privacy protection (macOS) is worded as
        // the Windows ransomware-protection case.
        #[allow(unreachable_patterns)]
        other => match kind_name(other).as_str() {
            "locked" | "systemProtected" => {
                e.code = ErrorCode::AccessDenied;
                e.detail = Some(kind_name(other));
            }
            "privacyProtected" => e.code = ErrorCode::RansomwareProtection,
            _ => {}
        },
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

/// The contract's plan notes for one account. `take_over`: the user chose "Let Linkstone
/// manage this" for it; `different_login`: it is on another Battle.net login.
pub fn plan_notes(notes: &[ENote], take_over: bool, different_login: bool) -> Vec<PlanNote> {
    let mut out = Vec::new();
    if different_login {
        out.push(PlanNote::DifferentLogin);
    }
    for n in notes {
        let p = note(n);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    if take_over && !out.contains(&PlanNote::TakesOverOtherTool) {
        out.push(PlanNote::TakesOverOtherTool);
    }
    out
}

/// One engine note in the contract's shape. Every kind has its own; a kind a newer
/// engine adds arrives as `other` with its name.
pub fn note(n: &ENote) -> PlanNote {
    use PlanNote as P;
    match n {
        ENote::AlreadyLinked => P::AlreadyLinked,
        ENote::NewerThanMain { file } => match file_thing(*file) {
            Some(thing) => P::ChangedMoreRecently { thing },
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
        ENote::SettingsFileRefused { on_main, reason } => P::SettingsFileRefused {
            on_main: *on_main,
            reason: serde_json::to_value(reason)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_else(|| format!("{reason:?}")),
        },
        #[allow(unreachable_patterns)]
        other => P::Other {
            name: kind_name(other),
        },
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
        notes: plan_notes(&p.notes, take_over, different_login),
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

/// The questions the interface asks. `read_only_answered`: the request already carried
/// the answers (`skipReadOnly`), so those are not asked again. Take-over is asked through
/// the version card, and partly missing backups through History.
pub fn questions(q: &[EQuestion], read_only_answered: bool) -> Vec<PlanQuestion> {
    q.iter()
        .filter_map(|q| match q {
            EQuestion::Winner { new_main } => Some(PlanQuestion::WhichSettingsWin {
                new_main: new_main.0.clone(),
            }),
            EQuestion::ReplaceReadOnly { account, file } if !read_only_answered => {
                Some(PlanQuestion::ReplaceReadOnly {
                    account_id: account.0.clone(),
                    thing: file_thing(*file)?,
                })
            }
            // Asked only while the thing is left out: each one names a thing this plan
            // leaves out right now.
            EQuestion::MainLooksReset { thing, before, now } => {
                Some(PlanQuestion::MainLooksReset {
                    thing: file_thing(*thing)?,
                    before: *before,
                    now: *now,
                })
            }
            EQuestion::SettingsLookReset { group, before, now } => {
                Some(PlanQuestion::MainLooksReset {
                    thing: LinkThing::group(*group),
                    before: *before,
                    now: *now,
                })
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
            other => {
                return Err(UiError::unknown(format!(
                    "this cannot be done here now: {}",
                    serde_json::to_string(other).unwrap_or_else(|_| format!("{other:?}"))
                )));
            }
        };
        if !out.contains(&v) {
            out.push(v);
        }
    }
    Ok(out)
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
}
