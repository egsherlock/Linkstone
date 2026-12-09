// Parts of the interface that wait for the core. Each stays in the code, switched off here,
// so it comes back with one change when the core gains it.

/** "Back up everything now": `backup_everything` answers `notBuiltYet` in every build. */
export const BACKUP_BUILT = false;

/**
 * "Tell me if a game update breaks a link": the sign-in check is not built, so neither the
 * finished screen's offer nor the Settings switch is shown, and nothing on screen says that
 * Linkstone watches in the background.
 */
export const UPDATE_NOTICE_BUILT = false;
