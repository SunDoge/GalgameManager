//! Adapts native services to Tauri command arguments.
use tauri::AppHandle;

use crate::{
    archive::ArchiveInfo,
    db::{Config, ConfigPatch, settings::StorageConfig},
    error::Result,
    host::Host,
    sync::UploadConfigStatus,
};

#[tauri::command]
pub fn patch_config(app: AppHandle, patch: ConfigPatch) -> Result<()> {
    super::bindings::patch_config(Host::from_tauri(&app)?, patch)
}

#[tauri::command(async)]
pub async fn refresh_all_cover_colors(app: AppHandle) -> Result<()> {
    super::bindings::refresh_all_cover_colors(Host::from_tauri(&app)?).await
}

#[tauri::command]
pub fn clear_all_cover_colors(app: AppHandle) -> Result<()> {
    super::bindings::clear_all_cover_colors(Host::from_tauri(&app)?)
}

#[tauri::command(async)]
pub async fn list_local_archive(app: AppHandle, game_id: u32) -> Result<Vec<ArchiveInfo>> {
    super::bindings::list_local_archive(Host::from_tauri(&app)?, game_id).await
}

#[tauri::command]
pub fn delete_local_archive(app: AppHandle, game_id: u32, archive_filename: String) -> Result<()> {
    super::bindings::delete_local_archive(Host::from_tauri(&app)?, game_id, archive_filename)
}

#[tauri::command]
pub fn delete_local_archive_all(app: AppHandle, game_id: u32) -> Result<()> {
    super::bindings::delete_local_archive_all(Host::from_tauri(&app)?, game_id)
}

#[tauri::command]
pub fn rename_local_archive(
    app: AppHandle,
    game_id: u32,
    archive_filename: String,
    new_archive_filename: String,
) -> Result<()> {
    super::bindings::rename_local_archive(
        Host::from_tauri(&app)?,
        game_id,
        archive_filename,
        new_archive_filename,
    )
}

#[tauri::command(async)]
pub async fn archive(app: AppHandle, game_id: u32) -> Result<String> {
    super::bindings::archive(Host::from_tauri(&app)?, game_id).await
}

#[tauri::command(async)]
pub async fn extract(app: AppHandle, game_id: u32, archive_filename: String) -> Result<()> {
    super::bindings::extract(Host::from_tauri(&app)?, game_id, archive_filename).await
}

#[tauri::command(async)]
pub async fn list_archive(app: AppHandle, game_id: u32) -> Result<Vec<ArchiveInfo>> {
    super::bindings::list_archive(Host::from_tauri(&app)?, game_id).await
}

#[tauri::command(async)]
pub async fn upload_archive(app: AppHandle, game_id: u32, archive_filename: String) -> Result<()> {
    super::bindings::upload_archive(Host::from_tauri(&app)?, game_id, archive_filename).await
}

#[tauri::command(async)]
pub async fn delete_archive(app: AppHandle, game_id: u32, archive_filename: String) -> Result<()> {
    super::bindings::delete_archive(Host::from_tauri(&app)?, game_id, archive_filename).await
}

#[tauri::command(async)]
pub async fn delete_archive_all(app: AppHandle, game_id: u32) -> Result<()> {
    super::bindings::delete_archive_all(Host::from_tauri(&app)?, game_id).await
}

#[tauri::command(async)]
pub async fn pull_archive(app: AppHandle, game_id: u32, archive_filename: String) -> Result<()> {
    super::bindings::pull_archive(Host::from_tauri(&app)?, game_id, archive_filename).await
}

#[tauri::command(async)]
pub async fn rename_remote_archive(
    app: AppHandle,
    game_id: u32,
    archive_filename: String,
    new_archive_filename: String,
) -> Result<()> {
    super::bindings::rename_remote_archive(
        Host::from_tauri(&app)?,
        game_id,
        archive_filename,
        new_archive_filename,
    )
    .await
}

#[tauri::command(async)]
pub async fn test_storage_connection(
    app: AppHandle,
    storage: StorageConfig,
) -> std::result::Result<(), String> {
    super::bindings::test_storage_connection(
        Host::from_tauri(&app).map_err(|error| error.to_string())?,
        storage,
    )
    .await
}

#[tauri::command(async)]
pub async fn upload_config(app: AppHandle, safe: bool) -> Result<UploadConfigStatus> {
    super::bindings::upload_config(Host::from_tauri(&app)?, safe).await
}

#[tauri::command(async)]
pub async fn get_remote_config(app: AppHandle) -> Result<Option<Config>> {
    super::bindings::get_remote_config(Host::from_tauri(&app)?).await
}

#[tauri::command(async)]
pub async fn apply_remote_config(app: AppHandle, safe: bool) -> Result<(Option<Config>, bool)> {
    super::bindings::apply_remote_config(Host::from_tauri(&app)?, safe).await
}

#[tauri::command(async)]
pub async fn exec(app: AppHandle, game_id: u32) -> Result<()> {
    super::bindings::exec(Host::from_tauri(&app)?, game_id).await
}

#[tauri::command]
pub fn clear_all_daily_playtime(app: AppHandle) -> Result<()> {
    super::bindings::clear_all_daily_playtime(Host::from_tauri(&app)?)
}
