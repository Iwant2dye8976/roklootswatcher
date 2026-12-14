use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

use crate::tauri_app::commands::TauriAppState;

#[tauri::command]
pub fn lb_pick_file() -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new()
        .add_filter("Unity .lb bundle", &["lb"])
        .pick_file();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_pick_image() -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
        .pick_file();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_pick_save_png(default_name: String) -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("PNG Image", &["png"])
        .save_file();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_pick_save_lb(default_name: String) -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("Unity .lb bundle", &["lb"])
        .save_file();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_pick_any_file() -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new().pick_file();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_pick_save_any_file(default_name: String) -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .save_file();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_pick_folder() -> Result<Option<String>, String> {
    let picked = rfd::FileDialog::new().pick_folder();
    Ok(picked.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn lb_close(state: State<'_, TauriAppState>) -> Result<(), String> {
    crate::lb_studio::close_lb_file_impl(&state.lb_studio)?;
    crate::watcher::trim_memory_working_set();
    Ok(())
}

#[tauri::command]
pub async fn lb_open_file(
    state: State<'_, TauriAppState>,
    path: String,
) -> Result<crate::lb_studio::LbBundleSummary, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::open_lb_file_impl(&path, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio open task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_get_texture_data_url(
    state: State<'_, TauriAppState>,
    path_id: String,
) -> Result<String, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::get_texture_data_url_impl(&path_id, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio texture encode task failed: {e}"))?
}

#[tauri::command]
pub fn lb_get_mesh_data(
    state: State<'_, TauriAppState>,
    path_id: String,
) -> Result<crate::lb_studio::LbMeshData, String> {
    crate::lb_studio::get_mesh_data_impl(&path_id, &state.lb_studio)
}

#[tauri::command]
pub fn lb_stage_delete_meshes(
    state: State<'_, TauriAppState>,
    path_ids: Vec<String>,
) -> Result<Vec<String>, String> {
    crate::lb_studio::stage_delete_meshes_impl(&path_ids, &state.lb_studio)
}

#[tauri::command]
pub fn lb_revert_deleted_meshes(
    state: State<'_, TauriAppState>,
    path_ids: Vec<String>,
) -> Result<Vec<String>, String> {
    crate::lb_studio::revert_deleted_meshes_impl(&path_ids, &state.lb_studio)
}

#[tauri::command]
pub async fn lb_stage_sprite_replacement(
    state: State<'_, TauriAppState>,
    sprite_id: String,
    custom_image_path: String,
    fit_mode: String,
) -> Result<crate::lb_studio::LbStagedPreview, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_sprite_replacement_impl(
            &sprite_id,
            &custom_image_path,
            &fit_mode,
            &lb_state,
        )
    })
    .await
    .map_err(|e| format!("LB Studio stage sprite task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_stage_texture_replacement(
    state: State<'_, TauriAppState>,
    texture_id: String,
    custom_image_path: String,
    fit_mode: String,
) -> Result<crate::lb_studio::LbStagedPreview, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_texture_replacement_impl(
            &texture_id,
            &custom_image_path,
            &fit_mode,
            &lb_state,
        )
    })
    .await
    .map_err(|e| format!("LB Studio stage texture task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_stage_delete_sprite(
    state: State<'_, TauriAppState>,
    sprite_id: String,
) -> Result<crate::lb_studio::LbStagedPreview, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_delete_sprite_impl(&sprite_id, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio delete sprite task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_revert_staged(
    state: State<'_, TauriAppState>,
    id: String,
    texture_id: String,
) -> Result<String, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::revert_staged_impl(&id, &texture_id, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio revert task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_slice_texture(
    state: State<'_, TauriAppState>,
    texture_id: String,
    mode: String,
    cols: u32,
    rows: u32,
) -> Result<Vec<crate::lb_studio::LbSpriteMeta>, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::slice_texture_virtual_sprites_impl(
            &texture_id,
            &mode,
            cols,
            rows,
            &lb_state,
        )
    })
    .await
    .map_err(|e| format!("LB Studio slice texture task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_rename_sprite(
    state: State<'_, TauriAppState>,
    sprite_id: String,
    new_name: String,
) -> Result<crate::lb_studio::LbSpriteMeta, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::rename_sprite_impl(&sprite_id, &new_name, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio rename sprite task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_export_selected_sprites(
    state: State<'_, TauriAppState>,
    sprite_ids: Vec<String>,
    out_dir: String,
) -> Result<usize, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::export_selected_sprites_impl(&sprite_ids, &out_dir, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio export selected sprites task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_stage_material_prop(
    state: State<'_, TauriAppState>,
    path_id: String,
    offset: usize,
    values: Vec<f32>,
) -> Result<(), String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_material_prop_impl(&path_id, offset, values, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio stage material task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_revert_material(
    state: State<'_, TauriAppState>,
    path_id: String,
) -> Result<(), String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::revert_material_impl(&path_id, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio revert material task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_get_text_asset_content(
    state: State<'_, TauriAppState>,
    path_id: String,
) -> Result<crate::lb_studio::LbTextAssetContent, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::get_text_asset_content_impl(&path_id, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio get text asset task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_stage_text_asset(
    state: State<'_, TauriAppState>,
    path_id: String,
    text: String,
) -> Result<usize, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_text_asset_impl(&path_id, text, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio stage text asset task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_stage_text_asset_file(
    state: State<'_, TauriAppState>,
    path_id: String,
    file_path: String,
) -> Result<usize, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_text_asset_file_impl(&path_id, &file_path, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio stage text asset file task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_revert_text_asset(
    state: State<'_, TauriAppState>,
    path_id: String,
) -> Result<(), String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::revert_text_asset_impl(&path_id, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio revert text asset task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_export_text_asset(
    state: State<'_, TauriAppState>,
    path_id: String,
    out_path: String,
) -> Result<(), String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::export_text_asset_impl(&path_id, &out_path, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio export text asset task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_stage_skel_edits(
    state: State<'_, TauriAppState>,
    path_id: String,
    edits: Vec<(usize, f32)>,
) -> Result<usize, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::stage_skel_edits_impl(&path_id, edits, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio stage skel edits task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_export_png(
    state: State<'_, TauriAppState>,
    kind: String,
    id: String,
    out_path: String,
) -> Result<(), String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::export_png_impl(&kind, &id, &out_path, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio export PNG task failed: {e}"))?
}

#[tauri::command]
pub fn lb_has_backup(path: String) -> bool {
    crate::lb_studio::has_lb_backup_impl(&path)
}

#[tauri::command]
pub async fn lb_restore_backup(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::lb_studio::restore_lb_backup_impl(&path))
        .await
        .map_err(|e| format!("LB Studio restore backup task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_repack(
    state: State<'_, TauriAppState>,
    out_path: String,
    backup: bool,
) -> Result<crate::lb_studio::LbRepackResult, String> {
    let lb_state = Arc::clone(&state.lb_studio);
    tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::repack_lb_impl(&out_path, backup, &lb_state)
    })
    .await
    .map_err(|e| format!("LB Studio repack task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_scan_folder(folder: String) -> Result<Vec<crate::lb_studio::LbFileEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::lb_studio::scan_lb_folder_impl(&folder))
        .await
        .map_err(|e| format!("LB Studio scan folder task failed: {e}"))?
}

#[tauri::command]
pub async fn lb_batch_extract(
    app: AppHandle,
    files: Vec<String>,
    out_dir: String,
    jobs: usize,
    clean_raw: bool,
) -> Result<crate::lb_studio::LbBatchResult, String> {
    let res = tauri::async_runtime::spawn_blocking(move || {
        crate::lb_studio::batch_extract_impl(files, out_dir, jobs, clean_raw, |prog| {
            let _ = app.emit("lb-batch-progress", prog);
        })
    })
    .await
    .map_err(|e| format!("LB Studio batch extract task failed: {e}"))?;
    crate::watcher::trim_memory_working_set();
    res
}
