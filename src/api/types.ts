// Data shapes shared with the Rust core. Rust is the source: every type here is generated
// by ts-rs into src/bindings/ from the types in crates/linkstone-scan/src/view.rs and
// src-tauri/src/wire.rs, and re-exported so no component imports from src/bindings directly.
// Change a shape in Rust, then regenerate: LINKSTONE_WRITE_BINDINGS=1 cargo test -p linkstone-app bindings
// (a Rust test fails while src/bindings is stale). The contract table is src/api/CONTRACT.md.

// ---------------------------------------------------------------- ids and time
export type { VersionId } from '../bindings/VersionId';
export type { AccountId } from '../bindings/AccountId';
export type { CharacterId } from '../bindings/CharacterId';
export type { HistoryId } from '../bindings/HistoryId';
export type { PlanId } from '../bindings/PlanId';
export type { Time } from '../bindings/Time';

// ---------------------------------------------------------------- shared
export type { VersionCode } from '../bindings/VersionCode';
export type { LinkThing } from '../bindings/LinkThing';
export type { LinkSet } from '../bindings/LinkSet';

// ---------------------------------------------------------------- characters
export type { Playstyle } from '../bindings/Playstyle';
export type { Place } from '../bindings/Place';
export type { LastPlayed } from '../bindings/LastPlayed';
export type { Character } from '../bindings/Character';
export type { RealmSummary } from '../bindings/RealmSummary';

// ---------------------------------------------------------------- accounts
export type { AccountStatus } from '../bindings/AccountStatus';
export type { AccountCondition } from '../bindings/AccountCondition';
export type { StatusReason } from '../bindings/StatusReason';
export type { LoginGroup } from '../bindings/LoginGroup';
export type { AccountNote } from '../bindings/AccountNote';
export type { AccountView } from '../bindings/AccountView';
export type { BeforeLinking } from '../bindings/BeforeLinking';
export type { VersionDetail } from '../bindings/VersionDetail';
export type { PlanKind } from '../bindings/PlanKind';
export type { Plan } from '../bindings/Plan';
export type { BuildPlanRequest } from '../bindings/BuildPlanRequest';
export type { ReadOnlyFile } from '../bindings/ReadOnlyFile';
export type { PartialCounts } from '../bindings/PartialCounts';
export type { HistoryResult } from '../bindings/HistoryResult';
export type { VersionBytes } from '../bindings/VersionBytes';
export type { NotUndoable } from '../bindings/NotUndoable';

// ---------------------------------------------------------------- versions
export type { LookOnlyReason } from '../bindings/LookOnlyReason';
export type { AccountQuestion } from '../bindings/AccountQuestion';
export type { VersionCard } from '../bindings/VersionCard';
export type { FirstRunState } from '../bindings/FirstRunState';
export type { ClassicExpansion } from '../bindings/ClassicExpansion';
export type { VersionSummary } from '../bindings/VersionSummary';
export type { ScanResult } from '../bindings/ScanResult';
export type { MainProposal } from '../bindings/MainProposal';

// ---------------------------------------------------------------- plans, progress and results
export type { PlanNote } from '../bindings/PlanNote';
export type { AccountPlan } from '../bindings/AccountPlan';
export type { PlanQuestion } from '../bindings/PlanQuestion';
export type { Blocker } from '../bindings/Blocker';
export type { ErrorCode } from '../bindings/ErrorCode';
export type { UiError } from '../bindings/UiError';
export type { QuestionKind } from '../bindings/QuestionKind';
export type { AccountStep } from '../bindings/AccountStep';
export type { ProgressEvent } from '../bindings/ProgressEvent';
export type { FinishNote } from '../bindings/FinishNote';
export type { ApplyResult } from '../bindings/ApplyResult';
export type { BackupResult } from '../bindings/BackupResult';
export type { BackupReason } from '../bindings/BackupReason';
export type { BackUpNowResult } from '../bindings/BackUpNowResult';
export type { BackUpNowVersion } from '../bindings/BackUpNowVersion';
export type { SettingChange } from '../bindings/SettingChange';

// ---------------------------------------------------------------- history
export type { HistoryKind } from '../bindings/HistoryKind';
export type { BackupState } from '../bindings/BackupState';
export type { HistoryEntry } from '../bindings/HistoryEntry';
export type { MovedBack } from '../bindings/MovedBack';
export type { AccountNow } from '../bindings/AccountNow';
export type { UndoPreview } from '../bindings/UndoPreview';

// ---------------------------------------------------------------- app
export type { Settings } from '../bindings/Settings';
export type { AppInfo } from '../bindings/AppInfo';
export type { RecoveryItem } from '../bindings/RecoveryItem';
export type { RecoveryReport } from '../bindings/RecoveryReport';
export type { Attention } from '../bindings/Attention';
export type { AttentionKind } from '../bindings/AttentionKind';
export type { PickFolderResult } from '../bindings/PickFolderResult';

// ---------------------------------------------------------------- full backups (the Backups page)
export type { BackupsOverview } from '../bindings/BackupsOverview';
export type { BackupSettings } from '../bindings/BackupSettings';
export type { BackupSettingsChange } from '../bindings/BackupSettingsChange';
export type { HowOften } from '../bindings/HowOften';
export type { BackupFolderView } from '../bindings/BackupFolderView';
export type { BackupFolderState } from '../bindings/BackupFolderState';
export type { BackupFolderWarning } from '../bindings/BackupFolderWarning';
export type { BackupFolderChange } from '../bindings/BackupFolderChange';
export type { BackupSet } from '../bindings/BackupSet';
export type { BackupSetVersion } from '../bindings/BackupSetVersion';
export type { BackupSetState } from '../bindings/BackupSetState';
export type { BackupRecordState } from '../bindings/BackupRecordState';
export type { BackgroundState } from '../bindings/BackgroundState';
