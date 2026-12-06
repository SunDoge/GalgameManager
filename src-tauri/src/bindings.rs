// Tauri commands must accept owned arguments (serde deserializes from the IPC
// payload) and uniformly return Result<T> (for IPC error propagation), even
// when a particular command never fails. These are framework constraints, not
// design issues — suppress the pedantic lints module-wide.
#![allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)]

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

use chrono::Utc;
use log::info;
use struct_patch::Patch as _;

use crate::{
    archive::{ArchiveInfo, archive_impl, restore_impl},
    db::{
        CONFIG, Config, ConfigPatch,
        device::{DEVICE_UID, ResolveVar as _},
        saver::ConfigSaver,
    },
    error::{Error, Result},
    exec::launch_game_with_plugins,
    host::Host,
    logging::LogLevel,
    plugin::{SaveUploadDispatcher, Transaction},
    steam::SteamListResult,
    sync::{MyOperation, UploadConfigStatus, with_sync_game},
    update::UpdateStatus,
    utils::list_dir_all,
};

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn get_config() -> Result<Config> {
    let lock = CONFIG.lock();
    Ok(lock.clone())
}

/// Whether this launch started from a corrupted-config fallback (the broken
/// file was backed up as `config.toml.bak`, see `db::CONFIG`). The frontend
/// polls this once its listeners are up and warns the user — polling instead
/// of an emitted event so the notice can't be lost to the webview-load race.
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn config_was_corrupted() -> bool {
    crate::db::CONFIG_CORRUPTED.load(std::sync::atomic::Ordering::Relaxed)
}

// called from frontend, do not use it in other places
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn save_config(new_config: Config) -> Result<()> {
    let mut lock = CONFIG.lock();
    *lock = new_config;
    lock.last_updated = Utc::now();
    // Throttled: emit is skipped here because the frontend already holds
    // the freshest state and would otherwise just reconcile back to the
    // same value. The disk write is delegated to the background writer.
    ConfigSaver::request("frontend::save_config");
    Ok(())
}

/// Apply a partial patch to the global config. Used for the common
/// "user edited one field" save path.
///
/// Unlike [`save_config`], this only touches fields the patch explicitly
/// sets, leaving everything else (notably `use_time`, `daily_playtime` and
/// `last_played_time` just written by the game loop) untouched. This is
/// what fixes the long-standing race where a stale frontend snapshot
/// reverted the Rust side's recent writes.
///
/// `last_updated` is bumped here, same as `save_config`. The disk write is
/// throttled; emit is skipped for the same reason as `save_config`.
// called from frontend, do not use it in other places
pub fn patch_config(app: Host, patch: ConfigPatch) -> Result<()> {
    let mut lock = CONFIG.lock();
    // Live updates must be collected pre-apply: apply destroys the old plugin
    // configs the diff needs. Dispatched in the background after the lock is
    // released (platform work there — e.g. `wine regedit` — can block).
    let live_updates =
        crate::plugin::collect_live_updates(&lock, &patch, crate::exec::is_game_running);
    let language_before = lock.settings.appearance.language.clone();
    lock.apply(patch);
    lock.last_updated = Utc::now();
    let language_changed = lock.settings.appearance.language != language_before;
    drop(lock);
    if language_changed {
        // Re-translate backend-rendered surfaces (tray menu, notifications,
        // toasts) without a restart.
        crate::sync_locale_from_config();
        app.refresh_locale();
    }
    if !live_updates.is_empty() {
        crate::host::tasks::spawn(crate::plugin::dispatch_live_updates(app, live_updates));
    }
    ConfigSaver::request("frontend::patch_config");
    Ok(())
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn device_id() -> &'static str {
    *DEVICE_UID
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn resolve_var(s: &str) -> Result<String> {
    CONFIG.lock().resolve_var(s)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn log(level: LogLevel, msg: String) {
    log::log!(level.into(), "{msg}");
}

// region http

#[cfg_attr(feature = "tauri-app", tauri::command(async))]
pub async fn prepare_image(
    url: String,
    sha256: Option<String>,
    need_color: bool,
) -> Result<(String, Option<String>)> {
    crate::color::prepare_image(&url, sha256.as_deref(), need_color).await
}

/// Re-extract cover colors for all games in the background. See
/// [`crate::color::refresh_all_cover_colors`].
pub async fn refresh_all_cover_colors(app: Host) -> Result<()> {
    crate::color::refresh_all_cover_colors(&app).await
}

/// Drop every cached `cover_color`. See
/// [`crate::color::clear_all_cover_colors`].
pub fn clear_all_cover_colors(app: Host) -> Result<()> {
    crate::color::clear_all_cover_colors(&app)
}

// region update

/// Ask GitHub for the latest release and compare it with the running version.
/// See [`crate::update::check_update`].
#[cfg_attr(feature = "tauri-app", tauri::command(async))]
pub async fn check_update() -> Result<UpdateStatus> {
    crate::update::check_update().await
}

// region archive

/// Resolve the local backup directory for a game's archives:
/// `<app_local_data>/backup/<game_id>`.
#[inline]
fn game_backup_dir(app: &Host, game_id: u32) -> Result<PathBuf> {
    Ok(app
        .local_data_dir()
        .join("backup")
        .join(game_id.to_string()))
}

/// Reject archive filenames that are not a single plain path component, so a
/// crafted name (e.g. `../foo` or an absolute path) cannot escape the
/// per-game backup directory. Input comes from our own frontend — this is
/// defense in depth.
fn validate_archive_filename(name: &str) -> Result<()> {
    if Path::new(name).file_name() != Some(OsStr::new(name)) {
        return Err(Error::InvalidPath);
    }
    Ok(())
}

// Sync commands run on the main thread, where blocking IO (directory scans,
// steamlocate's registry/vdf walk, stat on network paths) freezes the whole
// window — hence async + spawn_blocking for the disk-bound parts.
pub async fn list_local_archive(app: Host, game_id: u32) -> Result<Vec<ArchiveInfo>> {
    let game_backup_dir = game_backup_dir(&app, game_id)?;

    crate::host::tasks::spawn_blocking(move || -> Result<Vec<ArchiveInfo>> {
        if !game_backup_dir.exists() {
            return Ok(vec![]);
        }
        Ok(list_dir_all(game_backup_dir)?)
    })
    .await
    .map_err(|e| Error::JoinError(e.to_string()))?
}

pub fn delete_local_archive(app: Host, game_id: u32, archive_filename: String) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    let game_backup_dir = game_backup_dir(&app, game_id)?;
    let archive_path = game_backup_dir.join(archive_filename);
    fs::remove_file(&archive_path)?;
    info!("delete local archive: {}", archive_path.display());
    Ok(())
}

pub fn delete_local_archive_all(app: Host, game_id: u32) -> Result<()> {
    let game_backup_dir = game_backup_dir(&app, game_id)?;
    fs::remove_dir_all(&game_backup_dir)?;
    info!("delete all local archive: {}", game_backup_dir.display());
    Ok(())
}

pub fn rename_local_archive(
    app: Host,
    game_id: u32,
    archive_filename: String,
    new_archive_filename: String,
) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    validate_archive_filename(&new_archive_filename)?;
    let game_backup_dir = game_backup_dir(&app, game_id)?;
    let archive_path = game_backup_dir.join(archive_filename);
    let new_archive_path = game_backup_dir.join(new_archive_filename);
    fs::rename(&archive_path, &new_archive_path)?;
    info!(
        "rename local archive: {} -> {}",
        archive_path.display(),
        new_archive_path.display()
    );
    Ok(())
}

// Plain sync commands would run on the main thread and freeze the whole
// window (webview included) for the duration of a multi-hundred-MB zstd
// job — hence async + spawn_blocking, which also keeps the CPU-bound work
// off the async runtime workers.
pub async fn archive(app: Host, game_id: u32) -> Result<String> {
    let game_backup_dir = game_backup_dir(&app, game_id)?;

    let (archive_conf, paths, device_name) = {
        let lock = CONFIG.lock();
        let archive_conf = lock.settings.archive.clone();
        let paths = lock.get_game_by_id(game_id)?.save_paths.clone();
        let device_name = lock
            .get_device()
            .map(|d| d.name.clone())
            .unwrap_or(format!("Unknown{}", lock.devices.len()));
        (archive_conf, paths, device_name)
    };

    // logged inner
    crate::host::tasks::spawn_blocking(move || {
        archive_impl(&device_name, &archive_conf, &game_backup_dir, &paths)
    })
    .await
    .map_err(|e| Error::JoinError(e.to_string()))?
}

pub async fn extract(app: Host, game_id: u32, archive_filename: String) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    let game_backup_dir = game_backup_dir(&app, game_id)?;

    let (archive_conf, paths) = {
        let lock = CONFIG.lock();
        let archive_conf = lock.settings.archive.clone();
        let paths = lock.get_game_by_id(game_id)?.save_paths.clone();
        (archive_conf, paths)
    };

    // logged inner
    crate::host::tasks::spawn_blocking(move || {
        restore_impl(&archive_conf, &game_backup_dir, &archive_filename, &paths)
    })
    .await
    .map_err(|e| Error::JoinError(e.to_string()))?
}

// region sync

#[inline]
fn build_operator_with_varmap(app: &Host) -> Result<Box<dyn MyOperation + Send + Sync>> {
    use std::time::Duration;

    let lock = CONFIG.lock();
    let varmap = lock.varmap();
    let io_timeout = Duration::from_secs(u64::from(lock.settings.sync_io_timeout_secs.max(1)));
    let non_io_timeout =
        Duration::from_secs(u64::from(lock.settings.sync_non_io_timeout_secs.max(1)));
    lock.settings
        .storage
        .build_operator_with_timeouts(app, varmap, io_timeout, non_io_timeout)
}

pub async fn list_archive(app: Host, game_id: u32) -> Result<Vec<ArchiveInfo>> {
    let op = build_operator_with_varmap(&app)?;
    with_sync_game(game_id, op.list_archive(game_id)).await
}

pub async fn upload_archive(app: Host, game_id: u32, archive_filename: String) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    info!("uploading archive: game_id={game_id}, archive_filename={archive_filename}");

    let tx = Transaction::new();
    let save_dispatcher = SaveUploadDispatcher::new(&app, game_id, tx.clone())?;

    if let Err(e) = save_dispatcher.dispatch_before(&archive_filename).await {
        tx.rollback();
        return Err(e);
    }

    if let Err(e) = with_sync_game(
        game_id,
        build_operator_with_varmap(&app)?.upload_archive(
            game_id,
            &archive_filename,
            &app.local_data_dir().join("backup"),
        ),
    )
    .await
    {
        tx.rollback();
        return Err(e);
    }

    save_dispatcher.dispatch_after(&archive_filename).await;

    Ok(())
}

pub async fn delete_archive(app: Host, game_id: u32, archive_filename: String) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    let op = build_operator_with_varmap(&app)?;
    with_sync_game(game_id, op.delete_archive(game_id, &archive_filename)).await
}

pub async fn delete_archive_all(app: Host, game_id: u32) -> Result<()> {
    let op = build_operator_with_varmap(&app)?;
    with_sync_game(game_id, op.delete_archive_all(game_id)).await
}

pub async fn pull_archive(app: Host, game_id: u32, archive_filename: String) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    let op = build_operator_with_varmap(&app)?;
    with_sync_game(
        game_id,
        op.pull_archive(
            game_id,
            &archive_filename,
            &app.local_data_dir().join("backup"),
        ),
    )
    .await
}

pub async fn rename_remote_archive(
    app: Host,
    game_id: u32,
    archive_filename: String,
    new_archive_filename: String,
) -> Result<()> {
    validate_archive_filename(&archive_filename)?;
    validate_archive_filename(&new_archive_filename)?;
    let op = build_operator_with_varmap(&app)?;
    with_sync_game(
        game_id,
        op.rename_archive(game_id, &archive_filename, &new_archive_filename),
    )
    .await
}

/// Operator needs to be cleaned every time the config of storage backend is
/// changed
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn clean_current_operator() {
    CONFIG.lock().settings.storage.clean_current_operator();
}

/// Probe a (possibly unsaved) storage configuration for reachability.
/// See [`crate::sync::test_storage_connection`]. Returns the full error
/// chain as a string so the settings page can surface the underlying cause
/// (DNS failure, 401, missing directory, ...) to the user.
pub async fn test_storage_connection(
    app: Host,
    storage: crate::db::settings::StorageConfig,
) -> std::result::Result<(), String> {
    crate::sync::test_storage_connection(&app, storage)
        .await
        .map_err(|e| crate::error::format_error_chain(&e))
}

pub async fn upload_config(app: Host, safe: bool) -> Result<UploadConfigStatus> {
    info!("upload_config triggered, safe: {safe}");
    let op = build_operator_with_varmap(&app)?;
    let res = op.upload_config(&app, safe).await?;
    // Read before the await; the CONFIG lock must not be held across it.
    let daily_backup = CONFIG.lock().settings.config_daily_backup;
    if matches!(res, UploadConfigStatus::Uploaded)
        && daily_backup
        && let Err(e) = op.replicate_config().await
    {
        log::error!("Failed to replicate config: {e}");
    }
    Ok(res)
}

// currently not used. please use apply_remote_config instead.
pub async fn get_remote_config(app: Host) -> Result<Option<Config>> {
    // prevent downloading config if storage is not configured
    if CONFIG.lock().settings.storage.is_not_set() {
        return Ok(None);
    }
    build_operator_with_varmap(&app)?.get_remote_config().await
}

pub async fn apply_remote_config(app: Host, safe: bool) -> Result<(Option<Config>, bool)> {
    build_operator_with_varmap(&app)?
        .apply_remote_config(&app, safe)
        .await
}

// region exec

pub async fn exec(app: Host, game_id: u32) -> Result<()> {
    launch_game_with_plugins(app, game_id).await
}

// currently not used
#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn is_game_running(game_id: u32) -> bool {
    crate::exec::is_game_running(game_id)
}

#[cfg_attr(feature = "tauri-app", tauri::command)]
pub fn running_game_ids() -> Vec<u32> {
    crate::exec::running_game_ids()
}

/// Check whether each path in `paths` exists on the local filesystem.
///
/// Resolves variables first, then checks existence. Returns a `Vec<bool>`
/// with the same length and order as the input.
#[cfg_attr(feature = "tauri-app", tauri::command(async))]
pub async fn paths_exist(paths: Vec<String>) -> Result<Vec<bool>> {
    // Variable resolution is cheap and stays under the lock; the stat calls
    // can hit network paths and go to the blocking pool.
    let resolved: Vec<Option<String>> = {
        let lock = CONFIG.lock();
        paths.iter().map(|p| lock.resolve_var(p).ok()).collect()
    };
    crate::host::tasks::spawn_blocking(move || {
        resolved
            .into_iter()
            .map(|r| r.is_some_and(|resolved| Path::new(&resolved).exists()))
            .collect::<Vec<bool>>()
    })
    .await
    .map_err(|e| Error::JoinError(e.to_string()))
}

/// Open the directory containing the game executable in the system file
/// manager. Steam games open their install dir instead (`steam://` URLs
/// have no parent).
#[cfg_attr(feature = "tauri-app", tauri::command(async))]
pub async fn open_game_dir(game_id: u32) -> Result<()> {
    // Clone out of the CONFIG lock: the Steam resolution below
    // (steamlocate: registry + library manifests) is synchronous IO and must
    // neither hold the lock nor run on the main thread.
    let (steam, raw_exe, varmap) = {
        let lock = CONFIG.lock();
        let game = lock.get_game_by_id(game_id)?;
        (
            game.steam.clone(),
            game.excutable_path.clone(),
            lock.varmap().clone(),
        )
    };

    let dir: PathBuf = crate::host::tasks::spawn_blocking(move || -> Result<PathBuf> {
        if let Some(steam) = &steam {
            crate::steam::resolve_app_install_dir(steam.appid)
                .or_else(|| {
                    varmap
                        .resolve_var(&steam.install_dir)
                        .ok()
                        .map(PathBuf::from)
                })
                .ok_or(Error::Launch)
        } else {
            let exe_path = raw_exe.as_deref().ok_or(Error::Launch)?;
            let resolved = varmap.resolve_var(exe_path)?;
            Path::new(&resolved)
                .parent()
                .ok_or_else(|| Error::InvalidCommand("no parent dir".into()))
                .map(Path::to_path_buf)
        }
    })
    .await
    .map_err(|e| Error::JoinError(e.to_string()))??;

    opener::open(&dir).map_err(Error::Open)?;
    Ok(())
}

// region steam

/// Scan the local Steam library for installed games (import candidates).
/// Only meant for the import dialog — never during normal browsing.
#[cfg_attr(feature = "tauri-app", tauri::command(async))]
pub async fn list_steam_games() -> Result<SteamListResult> {
    crate::host::tasks::spawn_blocking(crate::steam::list_installed_games)
        .await
        .map_err(|e| Error::JoinError(e.to_string()))?
}

// endregion

// region daily playtime

// NOTE: there is intentionally no `get_daily_playtime` command. The stats page
// reads `daily_playtime` from the reactive config store (`config://updated`),
// which is emitted by `update_game_time` on every save — keeping one source of
// truth and giving the charts live updates for free.

pub fn clear_all_daily_playtime(app: Host) -> Result<()> {
    let mut lock = CONFIG.lock();
    for game in &mut lock.games {
        game.daily_playtime.clear();
    }
    lock.save_and_emit(&app)
}

#[cfg(test)]
mod tests {
    use super::validate_archive_filename;

    #[test]
    fn archive_filename_must_be_a_single_component() {
        assert!(validate_archive_filename("2024-01-01_12-00.tar.zst").is_ok());
        assert!(validate_archive_filename("a b.sqfs").is_ok());

        assert!(validate_archive_filename("").is_err());
        assert!(validate_archive_filename("..").is_err());
        assert!(validate_archive_filename("../evil").is_err());
        assert!(validate_archive_filename("sub/dir").is_err());
        assert!(validate_archive_filename("/abs").is_err());
    }

    // Backslash is a separator only on Windows.
    #[cfg(windows)]
    #[test]
    fn archive_filename_rejects_windows_separators() {
        assert!(validate_archive_filename("..\\evil").is_err());
        assert!(validate_archive_filename("C:\\abs").is_err());
    }
}

/// Fields edited by the native library form. Optional updates preserve backend-owned state.
pub struct GameEdit {
    pub id: Option<u32>,
    pub name: String,
    pub executable: Option<String>,
    pub cover: Option<String>,
    pub save_paths: Vec<String>,
    pub plugins: Option<Vec<crate::plugin::PluginInstance>>,
    pub steam: Option<crate::steam::SteamInfo>,
    pub playtime_minutes: Option<u32>,
    pub dates: GameEditDates,
}

#[derive(Default)]
pub struct GameEditDates {
    pub added: Option<chrono::DateTime<Utc>>,
    pub last_played: Option<Option<chrono::DateTime<Utc>>>,
}

pub fn edit_game(host: &Host, edit: GameEdit) -> Result<u32> {
    let mut config = CONFIG.lock();
    let live_updates = match (edit.id, edit.plugins.as_ref()) {
        (Some(id), Some(plugins)) => {
            use struct_patch::list::ListPatchOp;
            let patch = ConfigPatch {
                games: vec![ListPatchOp::Modify {
                    id,
                    value: crate::db::GamePatch {
                        plugins: Some(plugins.clone()),
                        ..Default::default()
                    },
                }],
                ..Default::default()
            };
            crate::plugin::collect_live_updates(&config, &patch, crate::exec::is_game_running)
        },
        _ => Vec::new(),
    };
    let game = if let Some(id) = edit.id {
        config.get_game_by_id_mut(id)?
    } else {
        let id = config
            .games
            .iter()
            .map(|game| game.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| Error::Cloned("No game ID available".into()))?;
        let defaults = config.plugin_metadatas.defaults_for_new_game();
        config.games.push(crate::db::Game {
            id,
            added_time: Utc::now(),
            plugins: defaults,
            ..Default::default()
        });
        config.get_game_by_id_mut(id)?
    };
    game.name = edit.name;
    game.excutable_path = edit.executable;
    game.save_paths = edit.save_paths;
    if let Some(minutes) = edit.playtime_minutes {
        game.use_time = chrono::TimeDelta::new(
            i64::from(minutes) * 60 + game.use_time.num_seconds().rem_euclid(60),
            game.use_time.subsec_nanos().max(0) as u32,
        )
        .expect("u32 minutes and normalized subseconds fit in TimeDelta");
    }
    if let Some(added) = edit.dates.added {
        game.added_time = added;
    }
    if let Some(last_played) = edit.dates.last_played {
        game.last_played_time = last_played;
    }
    if let Some(plugins) = edit.plugins {
        game.plugins = plugins;
    }
    if let Some(steam) = edit.steam {
        game.steam = Some(steam);
    }
    if game.image_url != edit.cover {
        game.image_url = edit.cover;
        game.image_sha256 = None;
        game.cover_color = None;
    }
    let id = game.id;
    config.force_save_and_emit(host)?;
    drop(config);
    if !live_updates.is_empty() {
        crate::host::tasks::spawn(crate::plugin::dispatch_live_updates(
            host.clone(),
            live_updates,
        ));
    }
    Ok(id)
}

/// Change one day and apply the same delta to the all-time counter.
pub fn set_daily_playtime(
    host: &Host,
    id: u32,
    date: chrono::NaiveDate,
    seconds: u32,
) -> Result<()> {
    set_daily_playtimes(host, id, [(date, seconds)].into())
}

/// Apply all changed dates under one lock and update the total by their net difference.
pub fn set_daily_playtimes(
    host: &Host,
    id: u32,
    changes: std::collections::BTreeMap<chrono::NaiveDate, u32>,
) -> Result<()> {
    if changes.is_empty() {
        return Ok(());
    }
    let mut config = CONFIG.lock();
    let game = config.get_game_by_id_mut(id)?;
    let changes: Vec<_> = changes
        .into_iter()
        .map(|(date, seconds)| (date.to_string(), seconds))
        .collect();
    let delta = changes
        .iter()
        .try_fold(0_i64, |delta, (date, seconds)| {
            let previous = game.daily_playtime.get(date).copied().unwrap_or_default();
            delta.checked_add(i64::from(*seconds) - i64::from(previous))
        })
        .and_then(chrono::TimeDelta::try_seconds);
    let total = delta
        .and_then(|delta| game.use_time.checked_add(&delta))
        .ok_or_else(|| Error::Cloned("Playtime is out of range".into()))?;
    game.use_time = total.max(chrono::TimeDelta::zero());
    for (date, seconds) in changes {
        if seconds == 0 {
            game.daily_playtime.remove(&date);
        } else {
            game.daily_playtime.insert(date, seconds);
        }
    }
    config.force_save_and_emit(host)
}

pub fn remove_game(host: &Host, id: u32) -> Result<()> {
    if crate::exec::is_game_running(id) {
        return Err(Error::Cloned("Close the game before removing it".into()));
    }
    let mut config = CONFIG.lock();
    let index = config
        .games
        .iter()
        .position(|game| game.id == id)
        .ok_or(Error::GameNotFound)?;
    config.games.remove(index);
    config.force_save_and_emit(host)
}

/// Change the current device without overwriting other devices or unrelated settings.
pub fn edit_current_device(
    host: &Host,
    name: String,
    variables: crate::db::device::VarMap,
) -> Result<()> {
    let mut config = CONFIG.lock();
    if let Some(device) = config.get_device_mut() {
        device.name = name;
        device.variables = variables;
    } else {
        config.devices.push(crate::db::device::Device {
            name,
            uid: DEVICE_UID.to_string(),
            variables,
        });
    }
    config.settings.storage.clean_current_operator();
    config.force_save_and_emit(host)
}
