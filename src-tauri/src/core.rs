//! Everything the commands do, without Tauri, so tests can run the same handlers the
//! window calls against fake installs in temp folders.
//!
//! Everything that only reads goes through [`ReadOnlyFs`] and [`ReadOnlyLinks`], which
//! refuse every change; Linkstone's own preferences go through [`ScopedFs`], which refuses
//! anything outside the app data folder. Only the `changes` build ([`crate::CHANGES`])
//! keeps the real platform as well, and uses it only inside the commands of [`changes`]
//! that change game files, one at a time.

mod backup;
mod backup_page;
mod changes;

pub use changes::{BringBackAnswers, bring_back_answers, replace_shared_taken, request_answers};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use jiff::Timestamp;
use linkstone_core::model::{AccountId, VersionId};
use linkstone_core::platform::{Fs, Platform};
use linkstone_scan::checks::{self, CheckOptions, Checks, SessionProbe, SyncRoot};
use linkstone_scan::detect::{self, PickedFolder, Scan, Version};
use linkstone_scan::report::{self, ReportContext};
use linkstone_scan::settings::{self, LoadState, Preferences};
use linkstone_scan::status::{self, Card, MainSource, Reason, StatusInput, VersionStatus};
use linkstone_scan::view::{
    self, BlockerView, CharacterView, MainProposalView, ScanResult, VersionDetail, ViewContext,
};
use linkstone_scan::{Locations, ScanOptions};

use crate::app_prefs::{self, AppPrefs};
use crate::backups;
use crate::guard::{ReadOnlyFs, ReadOnlyLinks, ScopedFs};
use crate::history;
use crate::wire::{
    AppInfo, ErrorCode, HistoryResult, PickFolderResult, PickOutcome, PlatformName, Settings,
    UiError,
};

/// How the core is put together. The app builds one from the real machine; tests build
/// one from a fake install.
pub struct CoreConfig {
    /// Linkstone's own data folder: preferences and logs only.
    pub app_dir: PathBuf,
    /// Every `product.db` to read.
    pub product_dbs: Vec<PathBuf>,
    /// The real platform. The core wraps it so that game folders are only ever read.
    pub platform: Platform,
    pub session: Arc<dyn SessionProbe>,
    pub sync_roots: Vec<SyncRoot>,
    /// Replaced by `%USERPROFILE%` or `~` in the report.
    pub user_profile: Option<PathBuf>,
    /// The person's Documents folder as the system names it (Windows: the Documents known
    /// folder, wherever it was redirected; macOS: `~/Documents`; Linux: the XDG documents
    /// folder). The default backup folder goes in it; `None`, or not a plain folder when
    /// looked at, and it goes in the user folder instead.
    pub documents: Option<PathBuf>,
    pub app_version: String,
    pub webview_version: Option<String>,
    pub run_from_zip: bool,
    /// How long to wait between checks while the game is open during a change (2 s in
    /// the app; tests use a few milliseconds).
    pub game_wait: Duration,
}

struct State {
    prefs: Preferences,
    app: AppPrefs,
    /// The one scan result kept between calls, refreshed on demand.
    scan: Option<Arc<Scan>>,
    /// The last save of preferences failed.
    prefs_read_only: bool,
    /// The record of full backups (`backups.json`).
    backups: backups::Store,
}

pub struct AppCore {
    /// Read-only: every change is refused.
    platform: Platform,
    /// Writes only inside `app_dir`.
    prefs_fs: ScopedFs,
    app_dir: PathBuf,
    product_dbs: Vec<PathBuf>,
    session: Arc<dyn SessionProbe>,
    sync_roots: Vec<SyncRoot>,
    user_profile: Option<PathBuf>,
    documents: Option<PathBuf>,
    app_version: String,
    webview_version: Option<String>,
    run_from_zip: bool,
    state: Mutex<State>,
    /// One detection at a time.
    scanning: Mutex<()>,
    /// The real platform, for changing game files. `None` in the look-only build.
    write_platform: Option<Platform>,
    /// One change at a time across the whole app; a second gets `busy`.
    writing: Mutex<()>,
    /// Plans built for review, by plan id, until applied or the app closes.
    plans: Mutex<HashMap<String, changes::CachedPlan>>,
    /// Plan ids replaced by a rebuild (after "something changed on disk"), each with the
    /// id that replaced it. Never applied again.
    dead_plans: Mutex<HashMap<String, String>>,
    /// Bytes the last plan for each version needs, for the space blocker.
    last_need: Mutex<HashMap<String, u64>>,
    /// Start-up recovery: whether it ran, and the versions it has cleared for changes.
    recovery: Mutex<changes::RecoveryState>,
    /// The change running now, for `cancel_waiting`.
    running: Mutex<Option<changes::Running>>,
    /// Per version: what recovery or the last run could not match, with the step a
    /// person can take; shown on the look-only card.
    attention: Mutex<HashMap<String, Vec<crate::wire::Attention>>>,
    /// The preferences are a link: never read or written (N3-8).
    prefs_locked: bool,
    /// Closing while files are being changed waits (CR-08, N3-11).
    close_guard: Arc<crate::close_guard::CloseGuard>,
    /// The real disk, used only by "Back up everything now" through
    /// [`crate::guard::BackupFs`], which writes only inside the folder the user picked.
    real_fs: Arc<dyn Fs>,
    /// One backup at a time.
    backing_up: Mutex<()>,
    /// Set by `cancel_backup`; asked between files.
    backup_cancel: Arc<std::sync::atomic::AtomicBool>,
    game_wait: Duration,
}

/// A version with its evaluation and live checks.
struct Evaluated {
    status: VersionStatus,
    checks: Checks,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic aborts the process (release profile), so a poisoned lock only happens in
    // tests; the data is still the last consistent value.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn no_version(id: &str) -> UiError {
    UiError::unknown(format!("no version with id {id}"))
}

/// The hidden versions as they apply to the versions `found`: the stored set, except
/// that when it holds every version found (the last shown one went away, say), none is
/// hidden, so the list is never empty. The stored set is not changed by this.
fn effective_hidden(
    found: &std::collections::BTreeSet<String>,
    stored: &std::collections::BTreeSet<String>,
) -> std::collections::BTreeSet<String> {
    if !found.is_empty() && found.is_subset(stored) {
        stored.difference(found).cloned().collect()
    } else {
        stored.clone()
    }
}

/// R6-5: a folder about to be handed to the opener ("Show in File Explorer") must be a
/// plain folder now, inspected without following links. A file there would be opened in
/// its default program, a link would lead elsewhere: both, and nothing at all, are
/// refused as `backupMissing`.
fn plain_folder(platform: &Platform, path: PathBuf) -> Result<PathBuf, UiError> {
    match platform.links.inspect(&path) {
        Ok(linkstone_core::platform::Node::Directory { .. }) => Ok(path),
        _ => Err(UiError::new(
            ErrorCode::BackupMissing,
            "the folder is not there any more",
        )),
    }
}

/// Names no account: an account's id is its folder name, the Battle.net account number,
/// and details reach "Copy report" (AP-06).
fn no_account(_id: &str) -> UiError {
    UiError::unknown("no account with that id")
}

impl AppCore {
    pub fn new(config: CoreConfig) -> AppCore {
        let real_fs: Arc<dyn Fs> = config.platform.fs.clone();
        let write_platform = crate::CHANGES.then(|| config.platform.clone());
        let mut platform = config.platform;
        platform.fs = Arc::new(ReadOnlyFs(real_fs.clone()));
        platform.links = Arc::new(ReadOnlyLinks(platform.links.clone()));
        let real_fs_for_backup = real_fs.clone();
        let prefs_fs = ScopedFs::new(real_fs, config.app_dir.clone());

        let (prefs, load_state) = settings::load(&prefs_fs, &config.app_dir);
        if !matches!(load_state, LoadState::Ok | LoadState::Missing) {
            log::warn!("preferences: {load_state:?}");
        }
        let (mut app, loaded) = app_prefs::load(&prefs_fs, &config.app_dir);
        let mut prefs = prefs;
        // Answered questions used to live in app-settings.json; they belong to the
        // detection crate's preferences now, which the evaluation reads.
        let moved = app_prefs::take_dismissed_questions(&mut app, &mut prefs);
        // The data folder must be usable; if it cannot even be created, say so in the
        // interface (AP-02) and carry on with defaults.
        // N3-8: Linkstone's own preferences are never read or written through a link. A
        // link at either file or at the folder: start with defaults, change nothing, and
        // say the preferences cannot be saved.
        // R6-11: a damaged or too large app-settings.json that could not be kept aside is
        // never written over: nothing is saved this session, as for a link.
        let prefs_locked =
            settings::own_place_is_link(&prefs_fs, &config.app_dir, settings::FILE_NAME)
                || settings::own_place_is_link(&prefs_fs, &config.app_dir, app_prefs::FILE_NAME)
                || loaded == app_prefs::Loaded::KeepAsIs;
        if prefs_locked {
            log::warn!("the preferences are a link or could not be kept: not read, not written");
            app = AppPrefs::default();
        }
        let prefs = if prefs_locked {
            Preferences::default()
        } else {
            prefs
        };
        let prefs_read_only =
            prefs_locked || app_prefs::create_dirs(&prefs_fs, &config.app_dir).is_err();
        // The record of backups, in its own file. Records still in app-settings.json (an
        // older Linkstone) move there once; they leave app-settings.json only after
        // backups.json holding them is safely written (BK-06).
        let mut store = backups::load(
            &prefs_fs,
            &config.app_dir,
            prefs_locked,
            platform.clock.now(),
        );
        if !app.backups.is_empty() {
            let moved = backups::migrate(&app.backups, &mut store);
            let saved = !prefs_read_only
                && backups::save(&prefs_fs, &config.app_dir, &store)
                    .map_err(|e| log::warn!("the record of backups could not be moved: {e}"))
                    .is_ok();
            if saved {
                app.backups.clear();
                if let Err(e) = app_prefs::save(&prefs_fs, &config.app_dir, &app) {
                    log::warn!("app settings could not be saved after moving backups: {e}");
                }
                log::info!("moved {moved} backup records to {}", backups::FILE_NAME);
            }
        }
        if moved && !prefs_read_only {
            let saved = settings::save(&prefs_fs, &config.app_dir, &prefs)
                .map_err(|e| e.to_string())
                .and_then(|()| {
                    app_prefs::save(&prefs_fs, &config.app_dir, &app).map_err(|e| e.to_string())
                });
            if let Err(e) = saved {
                log::warn!("answered questions could not be moved: {e}");
            }
        }
        AppCore {
            platform,
            prefs_fs,
            app_dir: config.app_dir,
            product_dbs: config.product_dbs,
            session: config.session,
            sync_roots: config.sync_roots,
            user_profile: config.user_profile,
            documents: config.documents,
            app_version: config.app_version,
            webview_version: config.webview_version,
            run_from_zip: config.run_from_zip,
            state: Mutex::new(State {
                prefs,
                app,
                scan: None,
                prefs_read_only,
                backups: store,
            }),
            scanning: Mutex::new(()),
            write_platform,
            writing: Mutex::new(()),
            plans: Mutex::new(HashMap::new()),
            dead_plans: Mutex::new(HashMap::new()),
            last_need: Mutex::new(HashMap::new()),
            recovery: Mutex::new(changes::RecoveryState::default()),
            running: Mutex::new(None),
            attention: Mutex::new(HashMap::new()),
            real_fs: real_fs_for_backup,
            close_guard: Arc::new(crate::close_guard::CloseGuard::default()),
            prefs_locked,
            backing_up: Mutex::new(()),
            backup_cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            game_wait: config.game_wait,
        }
    }

    /// The platform the core reads game folders through (read-only).
    pub fn platform(&self) -> &Platform {
        &self.platform
    }

    /// The folder an attention item points at, for "Show in File Explorer": the item's
    /// own folder, or the folder holding it when it is a file. Only items the app itself
    /// reported, by id; never a path from the interface.
    pub fn attention_folder(
        &self,
        version_id: &str,
        attention_id: &str,
    ) -> Result<PathBuf, UiError> {
        let rel = lock(&self.attention)
            .get(version_id)
            .and_then(|l| l.iter().find(|a| a.id == attention_id))
            .map(|a| PathBuf::from(&a.path))
            .ok_or_else(|| UiError::unknown(format!("no attention item {attention_id}")))?;
        if rel.as_os_str().is_empty()
            || !rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Err(UiError::unknown(
                "the attention item's place is not inside the version",
            ));
        }
        let full = self.version_folder(version_id)?.join(rel);
        let is_dir = self
            .platform
            .fs
            .file_info(&full)
            .is_ok_and(|i| i.is_dir && !i.is_link);
        let folder = if is_dir {
            full
        } else {
            full.parent().map(Path::to_path_buf).unwrap_or(full)
        };
        // R6-5: only a plain folder reaches the opener.
        plain_folder(&self.platform, folder)
    }

    /// The close guard (the window asks it before closing).
    pub fn close_guard(&self) -> &crate::close_guard::CloseGuard {
        &self.close_guard
    }

    pub fn app_dir(&self) -> &Path {
        &self.app_dir
    }

    fn now(&self) -> Timestamp {
        self.platform.clock.now()
    }

    // -----------------------------------------------------------------------------------
    // Scanning and evaluating

    /// Detect every install again and keep the result.
    fn detect(&self) -> Arc<Scan> {
        let _one = lock(&self.scanning);
        let (known, forever) = {
            let st = lock(&self.state);
            (
                st.prefs.known_install_paths(),
                st.prefs.forever_servers.clone(),
            )
        };
        let locations = Locations {
            product_dbs: self.product_dbs.clone(),
            extra_roots: known,
            preferences_dir: Some(self.app_dir.clone()),
        };
        let options = ScanOptions {
            now: self.now(),
            forever_servers: forever.clone(),
        };
        let scan = Arc::new(detect::scan(&self.platform, &locations, &options));
        let mut st = lock(&self.state);
        if scan.forever_servers != forever {
            st.prefs.forever_servers = scan.forever_servers.clone();
            self.save_prefs(&mut st);
        }
        st.scan = Some(scan.clone());
        scan
    }

    /// The kept scan, or a fresh one when there is none yet.
    fn current_scan(&self) -> Arc<Scan> {
        let kept = lock(&self.state).scan.clone();
        kept.unwrap_or_else(|| self.detect())
    }

    fn checks(&self, version: &Version) -> Checks {
        let need = lock(&self.last_need).get(&version.id.0).copied();
        checks::blockers(
            &self.platform,
            version,
            &CheckOptions {
                sync_roots: &self.sync_roots,
                session: self.session.as_ref(),
                need_bytes: need.filter(|n| *n > 0),
            },
        )
    }

    /// The preferences as evaluation sees them: with "Include old accounts" on, accounts
    /// left out only for not being played for a year count as switched on.
    fn evaluate(&self, version: &Version, prefs: &Preferences, include_old: bool) -> Evaluated {
        // The main of record lives with the install: when the journal names one, it wins
        // over the preferences, which are only a cache and are corrected here.
        let journal_main = linkstone_scan::history::read(self.platform.fs.as_ref(), &version.path)
            .main
            .filter(|m| version.account(m).is_some());
        let corrected;
        let prefs = match journal_main {
            Some(m) if prefs.version(&version.id).and_then(|p| p.main.as_deref()) != Some(&m) => {
                log::info!("the main of {} is taken from its history", version.id.0);
                let mut p = prefs.clone();
                p.version_mut(&version.id).main = Some(m.clone());
                let vid = version.id.clone();
                let _ = self.update_prefs(|saved, _| saved.version_mut(&vid).main = Some(m));
                corrected = p;
                &corrected
            }
            _ => prefs,
        };
        let checks = self.checks(version);
        let now = self.now();
        // Settings groups switched off now stop counting (`docs/COPY-OPTIONS.md` 6).
        let groups_on = lock(&self.state).app.link.groups();
        let run = |p: &Preferences| {
            status::evaluate_with(
                &self.platform,
                version,
                &StatusInput {
                    prefs: p,
                    checks: &checks,
                    now,
                },
                Some(&groups_on),
            )
        };
        let first = run(prefs);
        let old: Vec<AccountId> = first
            .rows
            .iter()
            .filter(|r| r.reason == Some(Reason::NotPlayedForAYear))
            .map(|r| r.account.clone())
            .collect();
        let status = if include_old && !old.is_empty() {
            let mut p = prefs.clone();
            let vp = p.version_mut(&version.id);
            for id in old {
                let a = vp.account_mut(&id);
                if a.include.is_none() {
                    a.include = Some(true);
                }
            }
            run(&p)
        } else {
            first
        };
        Evaluated { status, checks }
    }

    fn snapshot(&self) -> (Preferences, AppPrefs) {
        let st = lock(&self.state);
        (st.prefs.clone(), st.app.clone())
    }

    fn find_version<'a>(&self, scan: &'a Scan, id: &str) -> Result<&'a Version, UiError> {
        scan.version(id).ok_or_else(|| no_version(id))
    }

    /// The version from the kept scan; if it is not there, detect again once (a folder
    /// may have been added since).
    fn version(&self, id: &str) -> Result<(Arc<Scan>, usize), UiError> {
        let index = |s: &Scan| s.versions().position(|v| v.id.0 == id);
        let scan = self.current_scan();
        if let Some(i) = index(&scan) {
            return Ok((scan, i));
        }
        let scan = self.detect();
        index(&scan)
            .map(|i| (scan, i))
            .ok_or_else(|| no_version(id))
    }

    fn with_version<T>(
        &self,
        id: &str,
        f: impl FnOnce(&Version) -> Result<T, UiError>,
    ) -> Result<T, UiError> {
        let (scan, i) = self.version(id)?;
        let v = scan.versions().nth(i).ok_or_else(|| no_version(id))?;
        f(v)
    }

    // -----------------------------------------------------------------------------------
    // Preferences

    fn save_prefs(&self, st: &mut State) {
        if self.prefs_locked {
            st.prefs_read_only = true;
            return;
        }
        let result = settings::save(&self.prefs_fs, &self.app_dir, &st.prefs)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                app_prefs::save(&self.prefs_fs, &self.app_dir, &st.app).map_err(|e| e.to_string())
            });
        match result {
            Ok(()) => st.prefs_read_only = false,
            Err(e) => {
                log::error!("preferences could not be saved: {e}");
                st.prefs_read_only = true;
            }
        }
    }

    /// The main the evaluation found from links another tool made, if that is where this
    /// version's main comes from.
    fn inferred_main(&self, version_id: &str) -> Result<Option<AccountId>, UiError> {
        let (prefs, app) = self.snapshot();
        self.with_version(version_id, |v| {
            let st = self.evaluate(v, &prefs, app.include_old_accounts).status;
            Ok(match st.main_source {
                Some(MainSource::InferredFromLinks) => st.main,
                _ => None,
            })
        })
    }

    /// Any change the user makes to a version saves a main found from existing links, so
    /// it stops being an inference (it keeps its "found from links" mark for the note).
    fn keep_inferred_main(prefs: &mut Preferences, version_id: &str, main: Option<AccountId>) {
        if let Some(m) = main {
            let vp = prefs.version_mut(&VersionId(version_id.to_string()));
            if vp.main.is_none() {
                vp.main = Some(m.0);
                vp.main_found_from_links = true;
            }
        }
    }

    fn update_prefs(&self, f: impl FnOnce(&mut Preferences, &mut AppPrefs)) -> Result<(), UiError> {
        let mut st = lock(&self.state);
        let st = &mut *st;
        f(&mut st.prefs, &mut st.app);
        self.save_prefs(st);
        Ok(())
    }

    // -----------------------------------------------------------------------------------
    // Commands that only read

    pub fn app_info(&self) -> AppInfo {
        AppInfo {
            version: self.app_version.clone(),
            platform: if cfg!(target_os = "macos") {
                PlatformName::Macos
            } else {
                PlatformName::Windows
            },
            webview_version: self.webview_version.clone(),
            run_from_zip: self.run_from_zip,
            preferences_read_only: lock(&self.state).prefs_read_only,
            look_only: !crate::CHANGES,
        }
    }

    pub fn scan(&self, force: bool) -> ScanResult {
        let scan = if force {
            self.detect()
        } else {
            self.current_scan()
        };
        let (prefs, app) = self.snapshot();
        let hidden = Self::hidden_in(&scan, &app);
        let ctx = ViewContext {
            now: self.now(),
            prefs: &prefs,
            hidden_versions: &hidden,
        };
        let evaluate = |v: &Version| {
            let e = self.evaluate(v, &prefs, app.include_old_accounts);
            (e.status, Some(e.checks))
        };
        let mut result = view::scan_result(&scan, &evaluate, &ctx);
        for v in &mut result.versions {
            v.card.set_recovery_step(self.recovery_step(&v.id.0));
        }
        result
    }

    /// The step a person can take for a look-only version, when recovery or a run said.
    fn recovery_step(&self, version_id: &str) -> Option<String> {
        let found = lock(&self.attention);
        let list = found.get(version_id)?;
        let steps: Vec<&str> = list.iter().map(|a| a.help.as_str()).collect();
        (!steps.is_empty()).then(|| steps.join(" "))
    }

    /// The versions hidden in `scan`, as the list shows them ([`effective_hidden`]).
    fn hidden_in(scan: &Scan, app: &AppPrefs) -> std::collections::BTreeSet<String> {
        let found = scan.versions().map(|v| v.id.0.clone()).collect();
        effective_hidden(&found, &app.hidden_versions)
    }

    pub fn version_detail(&self, version_id: &str) -> Result<VersionDetail, UiError> {
        let (prefs, app) = self.snapshot();
        let hidden = Self::hidden_in(&self.current_scan(), &app);
        self.with_version(version_id, |v| {
            let e = self.evaluate(v, &prefs, app.include_old_accounts);
            let ctx = ViewContext {
                now: self.now(),
                prefs: &prefs,
                hidden_versions: &hidden,
            };
            let mut d = view::version_detail(
                v,
                &e.status,
                Some(&e.checks),
                &ctx,
                app.found_linked_dismissed.contains(version_id),
            );
            let step = self.recovery_step(version_id);
            d.card.set_recovery_step(step.clone());
            d.version.card.set_recovery_step(step);
            // N3-12: the "switched off after unlink" preference is per Windows user; the
            // install's own history is not. An account whose latest change there was an
            // unlink, and that is not linked now, says so whoever is signed in.
            let input = crate::engine_map::version_input(v, &e.status, &prefs, None);
            if let Ok(h) = linkstone_engine::history(&self.platform, &input) {
                for a in d.accounts.iter_mut() {
                    let linked = e.status.row(&a.id).is_some_and(|r| {
                        matches!(
                            r.status,
                            status::Status::Linked | status::Status::NeedsUpdate
                        )
                    }) || a.is_main;
                    if linked {
                        continue;
                    }
                    let latest = h.entries.iter().find(|x| {
                        x.state == linkstone_engine::EntryState::Done
                            && x.kind != Some(linkstone_engine::OpKind::Sweep)
                            && x.accounts.contains(&a.id)
                    });
                    if latest.is_some_and(|x| x.kind == Some(linkstone_engine::OpKind::UnlinkAll)) {
                        a.unlinked_by_choice = Some(true);
                    }
                }
            }
            // What each account had before it was first linked, only where bringing that
            // back for the account alone would be accepted now (read only). Only the build
            // that can bring things back offers it.
            if crate::CHANGES {
                match linkstone_engine::before_linking(&self.platform, &input) {
                    Ok(list) => {
                        for b in list {
                            if let Some(a) = d.accounts.iter_mut().find(|a| a.id == b.account) {
                                a.before_linking = Some(view::BeforeLinking {
                                    history_id: b.op.to_string(),
                                    when: b.when,
                                });
                            }
                        }
                    }
                    Err(err) => log::warn!("what accounts had before linking: {err}"),
                }
            }
            Ok(d)
        })
    }

    pub fn list_characters(
        &self,
        version_id: &str,
        account_id: &str,
    ) -> Result<Vec<CharacterView>, UiError> {
        self.with_version(version_id, |v| {
            let acc = v
                .account(account_id)
                .ok_or_else(|| no_account(account_id))?;
            Ok(view::character_list(acc))
        })
    }

    pub fn propose_main(&self, version_id: &str) -> Result<MainProposalView, UiError> {
        let (prefs, app) = self.snapshot();
        self.with_version(version_id, |v| {
            let e = self.evaluate(v, &prefs, app.include_old_accounts);
            view::main_proposal(v, &e.status)
                .ok_or_else(|| UiError::unknown("no account in this version can be the main"))
        })
    }

    pub fn blockers(&self, version_id: &str) -> Result<Vec<BlockerView>, UiError> {
        self.with_version(version_id, |v| Ok(view::blockers(&self.checks(v))))
    }

    pub fn history(&self, version_id: Option<&str>) -> Result<HistoryResult, UiError> {
        let scan = self.current_scan();
        let versions: Vec<&Version> = match version_id {
            Some(id) => vec![self.find_version(&scan, id)?],
            None => scan.versions().collect(),
        };
        let (prefs, app) = self.snapshot();
        let mut result = HistoryResult::default();
        // Each version's list is newest first by its own journal order; across versions
        // they are merged by time, so a version's own order is never changed.
        let mut lists: Vec<std::collections::VecDeque<crate::wire::HistoryEntry>> = Vec::new();
        for v in versions {
            let input = self.input_for(v, &prefs, &app, None).0;
            let (entries, older, stored) = history::entries(&self.platform, &input, crate::CHANGES);
            lists.push(entries.into());
            // "Back up everything now" backups, as their own list, merged by time below.
            lists.push(self.backup_entries(&v.id.0).into());
            result.older_backups += older;
            if stored > 0 {
                *result.stored_bytes.get_or_insert(0) += stored;
                result.stored_by_version.get_or_insert_with(Vec::new).push(
                    crate::wire::VersionBytes {
                        version_id: v.id.0.clone(),
                        bytes: stored,
                    },
                );
            }
        }
        loop {
            let next = lists
                .iter()
                .enumerate()
                .filter_map(|(i, l)| l.front().map(|e| (i, e.when.parse::<Timestamp>().ok())))
                .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)));
            let Some((i, _)) = next else { break };
            if let Some(e) = lists[i].pop_front() {
                result.entries.push(e);
            }
        }
        Ok(result)
    }

    /// The engine's view of a version, with its evaluation. `main` overrides the main the
    /// evaluation found (first run, before it is saved).
    fn input_for(
        &self,
        v: &Version,
        prefs: &Preferences,
        app: &AppPrefs,
        main: Option<AccountId>,
    ) -> (linkstone_engine::VersionInput, Evaluated) {
        let e = self.evaluate(v, prefs, app.include_old_accounts);
        let mut input = crate::engine_map::version_input(v, &e.status, prefs, main);
        // The main of record is the install's journal's, as the engine reads it.
        if let Ok(Some(m)) = linkstone_engine::current_main(&self.platform, &input) {
            input.main = Some(m);
        }
        (input, e)
    }

    pub fn get_settings(&self) -> Settings {
        let st = lock(&self.state);
        Settings {
            link: st.app.link,
            include_old_accounts: st.app.include_old_accounts,
            tell_me_after_update: st.prefs.update_notice,
            update_notice_offered: st.prefs.update_notice_offered,
        }
    }

    pub fn copy_report(&self) -> String {
        let scan = self.current_scan();
        let mut text = report::copy_report(
            &scan,
            &ReportContext {
                now: self.now(),
                app_version: self.app_version.clone(),
                user_profile: self.user_profile.clone(),
            },
        );
        let (prefs, app) = self.snapshot();
        text.push_str(if crate::CHANGES {
            "\nCards:\n"
        } else {
            "\nCards (look-only build):\n"
        });
        for v in scan.versions() {
            let e = self.evaluate(v, &prefs, app.include_old_accounts);
            let card = match &e.status.card {
                Card::LookOnly { reason, .. } => format!("lookOnly ({reason:?})"),
                Card::AccountQuestion { question, .. } => format!("accountQuestion ({question:?})"),
                other => other.kind_name().to_string(),
            };
            let blockers: Vec<String> = view::blockers(&e.checks)
                .iter()
                .filter_map(|b| {
                    serde_json::to_value(b)
                        .ok()?
                        .get("kind")?
                        .as_str()
                        .map(str::to_string)
                })
                .collect();
            let with_class = v
                .accounts
                .iter()
                .flat_map(|a| &a.characters)
                .filter(|c| c.class_id.is_some())
                .count();
            text.push_str(&format!(
                "  {}: card {card}; first run {:?}; blockers [{}]; characters with a class {with_class}\n",
                v.code.code(),
                e.status.first_run_state,
                blockers.join(", ")
            ));
        }
        {
            let st = lock(&self.state);
            let l = st.app.link;
            let on = |b: bool| if b { "on" } else { "off" };
            text.push_str(&format!(
                "Build: {}\nSwitches: addon settings {}, keybinds {}, macros {}, HUD layout {}, camera {}, nameplates {}, chat options {}, gameplay options {}\nBackups recorded: {}\n",
                if crate::CHANGES { "full" } else { "look-only" },
                on(l.addon_settings),
                on(l.keybinds),
                on(l.macros),
                on(l.hud_layout),
                on(l.camera),
                on(l.nameplates),
                on(l.chat_options),
                on(l.gameplay_options),
                st.backups.records.len()
            ));
        }
        if lock(&self.state).prefs_read_only {
            text.push_str("Preferences could not be saved on this PC.\n");
        }
        text
    }

    /// The version folder, for "Show the Retail folder". Only ever opened, never written.
    pub fn version_folder(&self, version_id: &str) -> Result<PathBuf, UiError> {
        self.with_version(version_id, |v| Ok(v.path.clone()))
    }

    /// The restore point folder of a history entry, for "Show in File Explorer". Only a
    /// plain folder is returned (R6-5): see [`plain_folder`].
    pub fn restore_point_folder(&self, history_id: &str) -> Result<PathBuf, UiError> {
        if let Some(folder) = self.backup_folder(history_id) {
            return folder;
        }
        let scan = self.current_scan();
        let (prefs, app) = self.snapshot();
        let found = scan
            .versions()
            .find_map(|v| {
                let input = self.input_for(v, &prefs, &app, None).0;
                history::restore_point_path(&self.platform, &input, history_id)
            })
            .ok_or_else(|| UiError::unknown(format!("no restore point for {history_id}")))?;
        plain_folder(&self.platform, found)
    }

    // -----------------------------------------------------------------------------------
    // Commands that write Linkstone's own preferences only

    /// Saves the settings and returns what was saved. "Tell me after a game update"
    /// changes only through `set_update_notice`, which is not offered yet.
    pub fn set_settings(&self, settings: Settings) -> Settings {
        let _ = self.update_prefs(|_, app| {
            app.link = settings.link;
            app.include_old_accounts = settings.include_old_accounts;
        });
        self.get_settings()
    }

    /// "Hide" or "Show" on a version in the list. Writes only the app's own settings
    /// file, so it works the same in the look-only build. Hiding only marks the version in
    /// `scan` (`hidden`) and leaves it out of `back_up_now` with no list; recovery, the
    /// game check, changes, Undo and History ignore it. Refused: an unknown version (as
    /// every command refuses one), and hiding the last version still shown (`unknown`,
    /// detail starting `lastVersionShown`).
    pub fn set_version_hidden(&self, version_id: &str, hidden: bool) -> Result<(), UiError> {
        // The same refusal as every command's for an id not found (detect once more).
        let (scan, _) = self.version(version_id)?;
        let found: std::collections::BTreeSet<String> =
            scan.versions().map(|v| v.id.0.clone()).collect();
        let mut st = lock(&self.state);
        let st = &mut *st;
        // What the person sees now: if every version found was hidden, all are shown.
        st.app.hidden_versions = effective_hidden(&found, &st.app.hidden_versions);
        if hidden {
            let still_shown = found
                .iter()
                .filter(|id| *id != version_id && !st.app.hidden_versions.contains(*id))
                .count();
            if still_shown == 0 {
                return Err(UiError::unknown(
                    "lastVersionShown: the last version still shown cannot be hidden",
                ));
            }
        }
        app_prefs::set_hidden(&mut st.app, version_id, hidden, &found);
        self.save_prefs(st);
        Ok(())
    }

    /// `nickname`: `None` leaves it; blank clears it. `include`: `None` leaves it.
    pub fn set_account_prefs(
        &self,
        version_id: &str,
        account_id: &str,
        nickname: Option<String>,
        include: Option<bool>,
    ) -> Result<(), UiError> {
        self.with_version(version_id, |v| {
            v.account(account_id)
                .map(|_| ())
                .ok_or_else(|| no_account(account_id))
        })?;
        let inferred = self.inferred_main(version_id)?;
        let vid = VersionId(version_id.to_string());
        let aid = AccountId(account_id.to_string());
        self.update_prefs(|prefs, _| {
            Self::keep_inferred_main(prefs, version_id, inferred);
            let a = prefs.version_mut(&vid).account_mut(&aid);
            if let Some(n) = nickname {
                let n = n.trim();
                a.nickname = (!n.is_empty()).then(|| n.to_string());
            }
            if let Some(i) = include {
                a.include = Some(i);
            }
        })
    }

    pub fn put_off_first_run(&self, version_id: &str) -> Result<(), UiError> {
        let inferred = self.inferred_main(version_id)?;
        let vid = VersionId(version_id.to_string());
        self.update_prefs(|prefs, _| {
            Self::keep_inferred_main(prefs, version_id, inferred);
            prefs.version_mut(&vid).first_run_put_off = true;
        })
    }

    /// First run only: records the chosen main in preferences. Once a main is in place,
    /// a different one goes through `build_plan` with `changeMain`.
    pub fn set_main(
        &self,
        version_id: &str,
        account_id: &str,
        _accept_warning: bool,
    ) -> Result<(), UiError> {
        let (prefs, app) = self.snapshot();
        self.with_version(version_id, |v| {
            let acc = v
                .account(account_id)
                .ok_or_else(|| no_account(account_id))?;
            if acc.folder_is_link {
                return Err(UiError::unknown(
                    "this account's folder is shared by another tool and cannot be the main",
                ));
            }
            let e = self.evaluate(v, &prefs, app.include_old_accounts);
            match &e.status.main {
                Some(m) if m.0 != account_id => Err(UiError::unknown(
                    "a main is already in place; change it through a plan",
                )),
                _ => Ok(()),
            }
        })?;
        let found = self
            .inferred_main(version_id)?
            .is_some_and(|m| m.0 == account_id);
        let vid = VersionId(version_id.to_string());
        self.update_prefs(|prefs, _| {
            let vp = prefs.version_mut(&vid);
            vp.main = Some(account_id.to_string());
            vp.first_run_put_off = false;
            vp.main_found_from_links |= found;
        })
    }

    /// "Not now" or "Leave it" on the version's account question: recorded in the
    /// preferences, which the evaluation reads, so the question stops driving the card and
    /// the row keeps a calm reason. For `outsideFolder` the account is also switched off
    /// (it stays not linked).
    pub fn dismiss_question(&self, version_id: &str) -> Result<(), UiError> {
        let (prefs, app) = self.snapshot();
        let (card, inferred) = self.with_version(version_id, |v| {
            let st = self.evaluate(v, &prefs, app.include_old_accounts).status;
            let inferred = match st.main_source {
                Some(MainSource::InferredFromLinks) => st.main.clone(),
                _ => None,
            };
            Ok((st.card, inferred))
        })?;
        let Card::AccountQuestion {
            question,
            account_id,
            ..
        } = card
        else {
            return Ok(());
        };
        let vid = VersionId(version_id.to_string());
        self.update_prefs(|prefs, _| {
            Self::keep_inferred_main(prefs, version_id, inferred);
            let vp = prefs.version_mut(&vid);
            if question == status::AccountQuestion::OutsideFolder {
                vp.account_mut(&account_id).include = Some(false);
            }
            vp.dismiss(&account_id, question);
        })
    }

    /// "Got it" on the one-time note. Also saves the main found from existing links.
    pub fn dismiss_found_linked(&self, version_id: &str) -> Result<(), UiError> {
        let inferred = self.inferred_main(version_id)?;
        self.update_prefs(|prefs, app| {
            Self::keep_inferred_main(prefs, version_id, inferred);
            app.found_linked_dismissed.insert(version_id.to_string());
        })
    }

    /// "Find it myself": a folder the user picked in the native dialog. Only read, and
    /// remembered as a place to look when it is inside a WoW install.
    pub fn add_picked_folder(&self, path: &Path) -> PickFolderResult {
        let display = path.to_string_lossy().into_owned();
        match detect::resolve_picked_folder(&self.platform, path) {
            PickedFolder::Root(root) => {
                let _ = self.update_prefs(|prefs, _| prefs.add_known_install(&root));
                self.detect();
                PickFolderResult {
                    path: Some(root.to_string_lossy().into_owned()),
                    result: PickOutcome::Root,
                }
            }
            PickedFolder::NotWow => PickFolderResult {
                path: Some(display),
                result: PickOutcome::NotWow,
            },
        }
    }
}
