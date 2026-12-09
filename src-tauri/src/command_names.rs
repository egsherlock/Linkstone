// Every command the window may call, in CONTRACT.md's order. One list for the build script
// (one `allow-<command>` permission each), the capability test and `src/bindings/commands.ts`.
// Included by `build.rs`, so plain comments only.

pub const COMMANDS: &[&str] = &[
    "app_info",
    "recover_pending",
    "scan",
    "version_detail",
    "list_characters",
    "propose_main",
    "set_main",
    "put_off_first_run",
    "build_plan",
    "blockers",
    "apply_plan",
    "cancel_waiting",
    "history",
    "preview_undo",
    "undo",
    "backup_everything",
    "cancel_backup",
    "get_settings",
    "set_settings",
    "set_account_prefs",
    "pick_folder",
    "open_restore_point",
    "reveal_version_folder",
    "reveal_attention",
    "open_system_settings",
    "copy_report",
    "set_update_notice",
    "dismiss_question",
    "dismiss_found_linked",
];

// Commands that would change game files. In the look-only build each one answers
// `notAvailableYet` (recover_pending answers an empty report), except
// `backup_everything` and `cancel_backup`, which work in every build: a backup never
// writes under a game folder.
pub const WRITE_COMMANDS: &[&str] = &[
    "recover_pending",
    "build_plan",
    "apply_plan",
    "cancel_waiting",
    "preview_undo",
    "undo",
    "set_update_notice",
];
