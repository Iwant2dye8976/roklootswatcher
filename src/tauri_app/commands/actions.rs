use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::analyzer::compute_ap_economics;
use crate::model::{
    format_num, AppLanguage, AppTheme, CloseBehavior, DateFilterPreset, FilterMode, SpeedupUnit,
};
use crate::tauri_app::dto::*;
use super::queries::{
    get_dashboard_data, get_initial_state, get_overlay_payload_internal, resolve_date_filter,
};
use super::{
    exe_base_dir, get_cloud_status_for_state, get_cloud_status_from_parts,
    reconcile_sync_worker_config, sync_settings_to_cloud_async, tray_menu_labels, write_atomic_str,
    TauriAppState,
};

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn set_filter_state(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    mode: FilterMode,
    date_preset: DateFilterPreset,
    date_from: String,
    date_to: String,
    account_uid: Option<String>,
    speedup_unit: Option<SpeedupUnit>,
) -> Result<DashboardDto, String> {
    let (start_date, end_date, days, clean_from, clean_to) =
        resolve_date_filter(date_preset, &date_from, &date_to);

    let normalized_acc = account_uid
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    {
        *state.selected_mode.lock().unwrap_or_else(|e| e.into_inner()) = mode;
        *state
            .selected_date_preset
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = date_preset;
        *state.date_from.lock().unwrap_or_else(|e| e.into_inner()) = clean_from;
        *state.date_to.lock().unwrap_or_else(|e| e.into_inner()) = clean_to;
        *state
            .selected_account
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = normalized_acc.clone();
        if let Some(su) = speedup_unit {
            *state.speedup_unit.lock().unwrap_or_else(|e| e.into_inner()) = su;
        }

        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.mode = Some(mode);
        if let Some(su) = speedup_unit {
            cfg.speedup_unit = su;
        }
        cfg.save();
    }

    state.watcher.set_filter_state_all(mode, normalized_acc.clone(), start_date, end_date, days);

    let cfg_snap = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    sync_settings_to_cloud_async(&cfg_snap);
    let overlay_payload = get_overlay_payload_internal(
        &state.watcher,
        &cfg_snap,
        normalized_acc.as_deref(),
        state.idle_secs(),
    );
    let _ = app.emit("overlay://updated", overlay_payload);

    get_dashboard_data(state)
}

#[tauri::command]
pub fn set_preferences(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    theme: AppTheme,
    language: AppLanguage,
    close_behavior: CloseBehavior,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.theme = theme;
        cfg.language = language;
        cfg.close_behavior = close_behavior;
        cfg.save();
    }
    state.watcher.set_language(language);

    if let Ok(guard) = state.tray_items.lock() {
        if let Some(ref items) = *guard {
            let (show_lbl, rescan_lbl, toggle_lbl, quit_lbl) =
                tray_menu_labels(language, state.watcher.is_watching());
            let _ = items.show.set_text(show_lbl);
            let _ = items.rescan.set_text(rescan_lbl);
            let _ = items.toggle.set_text(toggle_lbl);
            let _ = items.quit.set_text(quit_lbl);
        }
    }

    let cfg_snap = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    sync_settings_to_cloud_async(&cfg_snap);
    let sel_acc = state.selected_account_clone();
    let overlay_payload = get_overlay_payload_internal(
        &state.watcher,
        &cfg_snap,
        sel_acc.as_deref(),
        state.idle_secs(),
    );
    let _ = app.emit("overlay://updated", overlay_payload);
    Ok(())
}

#[tauri::command]
pub fn trigger_rescan(state: State<'_, TauriAppState>) -> Result<(), String> {
    state.watcher.rescan();
    Ok(())
}

#[tauri::command]
pub fn trigger_force_rescan(state: State<'_, TauriAppState>) -> Result<(), String> {
    state.watcher.rescan_force();
    Ok(())
}

#[tauri::command]
pub fn set_auto_scan(state: State<'_, TauriAppState>, enabled: bool) -> Result<bool, String> {
    let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
    cfg.auto_scan = enabled;
    cfg.save();
    Ok(enabled)
}

#[tauri::command]
pub fn toggle_watcher_pause(state: State<'_, TauriAppState>) -> Result<bool, String> {
    if state.watcher.is_watching() {
        state.watcher.stop();
        Ok(false)
    } else {
        state.watcher.start(false);
        Ok(true)
    }
}

#[tauri::command]
pub fn pick_mail_directory() -> Result<Option<String>, String> {
    let dialog = rfd::FileDialog::new().pick_folder();
    Ok(dialog.map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn set_mail_directory(state: State<'_, TauriAppState>, path: String) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Mail directory path cannot be empty".to_string());
    }
    let p = std::path::PathBuf::from(trimmed);
    if !p.is_dir() {
        return Err(format!("Directory does not exist: {}", p.display()));
    }
    state.watcher.set_mail_dir(p.clone());
    let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
    cfg.mail_dir = Some(p);
    cfg.save();
    Ok(())
}

#[tauri::command]
pub fn reset_default_mail_directory(state: State<'_, TauriAppState>) -> Result<String, String> {
    let def = crate::watcher::detect_default_mail_dir();
    let def_str = def.to_string_lossy().to_string();
    state.watcher.set_mail_dir(def.clone());
    let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
    cfg.mail_dir = Some(def);
    cfg.save();
    Ok(def_str)
}

#[tauri::command]
pub fn open_directory(state: State<'_, TauriAppState>, kind: String) -> Result<(), String> {
    let target_dir = match kind.as_str() {
        "mailcache" => state.watcher.get_mail_dir(),
        "vault" => {
            let vdir = state.watcher.get_vault_binary_dir();
            let _ = std::fs::create_dir_all(&vdir);
            vdir
        }
        _ => exe_base_dir(),
    };
    if !target_dir.exists() {
        return Err(format!("Directory does not exist: {}", target_dir.display()));
    }
    open::that(&target_dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_main_accounts(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    uids: Vec<String>,
) -> Result<(), String> {
    let cleaned: Vec<String> = uids
        .into_iter()
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
        .collect();
    state.watcher.set_main_account_uids(cleaned.clone());
    let cfg_snap = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.main_account_uids = cleaned;
        cfg.save();
        cfg.clone()
    };
    sync_settings_to_cloud_async(&cfg_snap);
    let _ = app.emit("watcher://updated", ());
    Ok(())
}

#[tauri::command]
pub fn set_ignore_non_main_reports(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    enabled: bool,
) -> Result<bool, String> {
    state.watcher.set_ignore_non_main_reports(enabled);
    let cfg_snap = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.ignore_non_main_reports = enabled;
        cfg.save();
        cfg.clone()
    };
    sync_settings_to_cloud_async(&cfg_snap);
    let _ = app.emit("watcher://updated", ());
    Ok(enabled)
}

#[tauri::command]
pub fn delete_secondary_records(
    app: AppHandle,
    state: State<'_, TauriAppState>,
) -> Result<usize, String> {
    let deleted = state.watcher.delete_non_main_records();
    let _ = app.emit("watcher://updated", ());
    Ok(deleted)
}

#[tauri::command]
pub fn export_active_data(
    state: State<'_, TauriAppState>,
    format: String,
) -> Result<Option<String>, String> {
    let records = state.watcher.get_active_records();
    let lang = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .language;
    let out_dir = exe_base_dir();
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");

    if format == "json" {
        let default_name = format!("rok_battles_{}.json", timestamp);
        let picked = rfd::FileDialog::new()
            .set_directory(&out_dir)
            .set_file_name(&default_name)
            .add_filter("JSON", &["json"])
            .save_file();
        let Some(file_path) = picked else {
            return Ok(None);
        };
        let stats = state.watcher.get_stats();
        crate::exporters::export_json(&records, &stats, &file_path)
            .map_err(|e| e.to_string())?;
        Ok(Some(file_path.to_string_lossy().to_string()))
    } else {
        let default_name = format!("rok_battles_{}.csv", timestamp);
        let picked = rfd::FileDialog::new()
            .set_directory(&out_dir)
            .set_file_name(&default_name)
            .add_filter("CSV", &["csv"])
            .save_file();
        let Some(file_path) = picked else {
            return Ok(None);
        };
        let csv_content = crate::exporters::generate_csv(&records, lang);
        write_atomic_str(&file_path, &csv_content)?;
        Ok(Some(file_path.to_string_lossy().to_string()))
    }
}

#[tauri::command]
pub fn get_clipboard_summary(state: State<'_, TauriAppState>) -> Result<String, String> {
    let stats = state.watcher.get_stats();
    let active_records = state.watcher.get_active_records();
    let cfg = state.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let lang = cfg.language;
    let su = *state.speedup_unit.lock().unwrap_or_else(|e| e.into_inner());
    let date_label = state.watcher.get_date_range_label();

    let (train_spd, heal_spd, univ_spd) = stats.compute_speedups_by_category();
    let total_spd = train_spd + heal_spd + univ_spd;
    let crystals = stats.compute_crystals();
    let gems = stats.compute_gems();
    let books = stats.compute_books_of_covenant();
    let arrows = stats.compute_arrows_of_resistance();
    let res = stats.compute_resources();
    let ap_econ = state
        .watcher
        .with_vault_records(|vault| compute_ap_economics(&active_records, vault));

    let summary = match lang {
        AppLanguage::Vietnamese => format!(
            "=== RoK Loot Watcher ({}) ===\n\
             Số báo cáo: {}\n\
             Pha lê: {} | Đá quý: {}\n\
             Sách giao ước: {} | Mũi tên chống trả: {}\n\
             Tăng tốc tổng: {} (Chung: {} | Huấn luyện: {} | Chữa lành: {})\n\
             Tài nguyên quy đổi: {} (Ngô: {} | Gỗ: {} | Đá: {} | Vàng: {})\n\
             Kinh tế AP: Tiêu hao ~{} AP | Hồi lại {} AP (Ròng: {} AP)",
            date_label,
            format_num(stats.total_battles as i64),
            format_num(crystals),
            format_num(gems),
            format_num(books),
            format_num(arrows),
            su.format_duration_for_language(total_spd as f64, lang),
            su.format_duration_for_language(univ_spd as f64, lang),
            su.format_duration_for_language(train_spd as f64, lang),
            su.format_duration_for_language(heal_spd as f64, lang),
            format_num(res.total_rss_val()),
            format_num(res.food_val),
            format_num(res.wood_val),
            format_num(res.stone_val),
            format_num(res.gold_val),
            format_num(ap_econ.total_ap_consumed),
            format_num(ap_econ.total_ap_recovered),
            format_num(ap_econ.net_ap_spent),
        ),
        AppLanguage::English => format!(
            "=== RoK Loot Watcher ({}) ===\n\
             Total Battles: {}\n\
             Crystals: {} | Gems: {}\n\
             Books of Covenant: {} | Arrows of Resistance: {}\n\
             Total Speedups: {} (Univ: {} | Training: {} | Healing: {})\n\
             Converted Resources: {} (Food: {} | Wood: {} | Stone: {} | Gold: {})\n\
             AP Economics: Est. Spent ~{} AP | Returned {} AP (Net: {} AP)",
            date_label,
            format_num(stats.total_battles as i64),
            format_num(crystals),
            format_num(gems),
            format_num(books),
            format_num(arrows),
            su.format_duration_for_language(total_spd as f64, lang),
            su.format_duration_for_language(univ_spd as f64, lang),
            su.format_duration_for_language(train_spd as f64, lang),
            su.format_duration_for_language(heal_spd as f64, lang),
            format_num(res.total_rss_val()),
            format_num(res.food_val),
            format_num(res.wood_val),
            format_num(res.stone_val),
            format_num(res.gold_val),
            format_num(ap_econ.total_ap_consumed),
            format_num(ap_econ.total_ap_recovered),
            format_num(ap_econ.net_ap_spent),
        ),
    };

    let current_mode = state.watcher.get_mode();
    let healing_records = state.watcher.get_filtered_healing_records(current_mode);
    let healing = crate::analyzer::compute_healing_summary(
        &healing_records,
        cfg.healing_speed_bonus,
        cfg.alliance_helps_count,
        cfg.vip_level,
    );
    let mut final_summary = summary;
    if healing.total_severely_wounded > 0 {
        match lang {
            AppLanguage::Vietnamese => {
                final_summary.push_str(&format!(
                    "\nBác sĩ trả về: {} trọng thương (T4: {} | T5: {})\n\
                     Chi phí chữa lành: {} (Ngô: {} | Gỗ: {} | Đá: {} | Vàng: {})\n\
                     Tăng tốc chữa lành cần: {} (Bao phủ: {}%)",
                    format_num(healing.total_severely_wounded as i64),
                    format_num(healing.t4_count as i64),
                    format_num(healing.t5_count as i64),
                    format_num(healing.total_rss_needed),
                    format_num(healing.food_needed),
                    format_num(healing.wood_needed),
                    format_num(healing.stone_needed),
                    format_num(healing.gold_needed),
                    su.format_duration_for_language((healing.final_speedup_seconds as f64) / 60.0, lang),
                    healing.speedup_coverage_pct,
                ));
            }
            AppLanguage::English => {
                final_summary.push_str(&format!(
                    "\nHospital: {} Severely Wounded (T4: {} | T5: {})\n\
                     Healing Cost: {} (Food: {} | Wood: {} | Stone: {} | Gold: {})\n\
                     Healing Speedup: {} (Loot Coverage: {}%)",
                    format_num(healing.total_severely_wounded as i64),
                    format_num(healing.t4_count as i64),
                    format_num(healing.t5_count as i64),
                    format_num(healing.total_rss_needed),
                    format_num(healing.food_needed),
                    format_num(healing.wood_needed),
                    format_num(healing.stone_needed),
                    format_num(healing.gold_needed),
                    su.format_duration_for_language((healing.final_speedup_seconds as f64) / 60.0, lang),
                    healing.speedup_coverage_pct,
                ));
            }
        }
    }

    Ok(final_summary)
}

#[tauri::command]
pub fn update_healing_config(
    state: State<'_, TauriAppState>,
    healing_speed_bonus: Option<f64>,
    alliance_helps_count: Option<u32>,
    vip_level: Option<u32>,
) -> Result<AppSnapshotDto, String> {
    {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(bonus) = healing_speed_bonus {
            cfg.healing_speed_bonus = bonus.max(0.0);
        }
        if let Some(helps) = alliance_helps_count {
            cfg.alliance_helps_count = helps.min(30);
        }
        if let Some(vip) = vip_level {
            cfg.vip_level = vip;
        }
        cfg.save();
    }
    let cfg_snap = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    sync_settings_to_cloud_async(&cfg_snap);
    get_initial_state(state)
}

#[tauri::command]
pub fn export_vault_backup(state: State<'_, TauriAppState>) -> Result<Option<String>, String> {
    let out_dir = exe_base_dir();
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let default_name = format!("rok_vault_backup_{}.json", timestamp);
    let picked = rfd::FileDialog::new()
        .set_directory(&out_dir)
        .set_file_name(&default_name)
        .add_filter("JSON", &["json"])
        .save_file();
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let json_data = state.watcher.export_vault_json()?;
    write_atomic_str(&file_path, &json_data)?;
    Ok(Some(file_path.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn import_vault_backup(
    app: AppHandle,
    state: State<'_, TauriAppState>,
) -> Result<Option<usize>, String> {
    let out_dir = exe_base_dir();
    let picked = rfd::FileDialog::new()
        .set_directory(&out_dir)
        .add_filter("JSON", &["json"])
        .pick_file();
    let Some(file_path) = picked else {
        return Ok(None);
    };
    let raw_json = std::fs::read_to_string(&file_path).map_err(|e| e.to_string())?;
    let imported = state.watcher.import_vault_json(&raw_json)?;
    state.watcher.recompute_filtered_records_and_stats();
    state
        .watcher
        .send_sync_command(crate::cloud_sync::SyncCommand::TriggerDelta);

    let _ = app.emit("watcher://updated", ());
    let cfg_snap = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    sync_settings_to_cloud_async(&cfg_snap);
    let sel_acc = state.selected_account_clone();
    let payload = get_overlay_payload_internal(
        &state.watcher,
        &cfg_snap,
        sel_acc.as_deref(),
        state.idle_secs(),
    );
    let _ = app.emit("overlay://updated", payload);
    Ok(Some(imported))
}

#[tauri::command]
pub fn clean_binary_vault(state: State<'_, TauriAppState>) -> Result<serde_json::Value, String> {
    let (deleted_files, freed_bytes) = state.watcher.clean_binary_vault()?;
    Ok(serde_json::json!({
        "deleted_files": deleted_files,
        "freed_bytes": freed_bytes,
    }))
}

#[tauri::command]
pub fn update_overlay_config(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    config: OverlayConfigUpdateDto,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(enabled) = config.enabled {
            cfg.overlay.enabled = enabled;
        }
        if let Some(mode) = config.mode {
            cfg.overlay.mode = mode;
        }
        if let Some(filter) = config.filter {
            cfg.overlay.filter = filter;
        }
        if let Some(opacity) = config.opacity {
            cfg.overlay.opacity = opacity.clamp(0.1, 1.0);
        }
        if let Some(text_hex) = config.text_color_hex {
            if !text_hex.trim().is_empty() {
                cfg.overlay.text_color_hex = text_hex;
            }
        }
        if let Some(accent_hex) = config.accent_color_hex {
            if !accent_hex.trim().is_empty() {
                cfg.overlay.accent_color_hex = accent_hex;
            }
        }
        if let Some(ox) = config.offset_x {
            cfg.overlay.offset_x = ox.max(0.0);
        }
        if let Some(oy) = config.offset_y {
            cfg.overlay.offset_y = oy.max(0.0);
        }
        if let Some(w) = config.width {
            cfg.overlay.width = w.clamp(180.0, 520.0);
        }
        if let Some(fs) = config.font_size {
            cfg.overlay.font_size = fs.clamp(8.0, 32.0);
        }
        if let Some(pinned) = config.pinned_items {
            cfg.overlay.pinned_items = pinned;
        }
        if let Some(hk) = config.hotkey_enabled {
            cfg.overlay.hotkey_enabled = hk;
        }
        if let Some(tb) = config.transparent_bg {
            cfg.overlay.transparent_bg = tb;
        }
        if let Some(fts) = config.fade_timeout_secs {
            cfg.overlay.fade_timeout_secs = fts;
        }
        if let Some(fs) = config.fade_style {
            cfg.overlay.fade_style = fs;
        }
        if let Some(fdo) = config.fade_dim_opacity {
            cfg.overlay.fade_dim_opacity = fdo.clamp(0.05, 0.90);
        }
        if let Some(cc) = config.card_count {
            cfg.overlay.card_count = cc.clamp(1, 5);
        }
        cfg.save();
    }

    let cfg_snap = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    sync_settings_to_cloud_async(&cfg_snap);
    if let Ok(mut ts) = state.last_mail_arrival.lock() {
        *ts = std::time::Instant::now();
    }
    let sel_acc = state.selected_account_clone();
    let payload = get_overlay_payload_internal(
        &state.watcher,
        &cfg_snap,
        sel_acc.as_deref(),
        0,
    );
    let _ = app.emit("overlay://updated", payload);
    Ok(())
}

#[tauri::command]
pub fn cancel_google_login(state: State<'_, TauriAppState>, app: AppHandle) -> Result<(), String> {
    state.cloud_login_cancel.store(true, Ordering::SeqCst);
    state.cloud_login_busy.store(false, Ordering::SeqCst);
    let _ = app.emit("cloud://updated", get_cloud_status_for_state(&state));
    Ok(())
}

#[tauri::command]
pub fn start_google_login(app: AppHandle, state: State<'_, TauriAppState>) -> Result<(), String> {
    let (url, key) = {
        let cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.cloud_auth.get_credentials()
    };
    if url.is_empty() || key.is_empty() {
        return Err("Supabase URL or Anon Key not configured".to_string());
    }
    if state.cloud_login_busy.swap(true, Ordering::SeqCst) {
        return Err("Google login is already in progress".to_string());
    }
    state.cloud_login_cancel.store(false, Ordering::SeqCst);

    let _ = app.emit("cloud://updated", get_cloud_status_for_state(&state));

    let watcher = Arc::clone(&state.watcher);
    let config = Arc::clone(&state.config);
    let sync_state = Arc::clone(&state.sync_worker.state);
    let sync_tx = state.sync_worker.tx.clone();
    let login_busy = Arc::clone(&state.cloud_login_busy);
    let login_cancel = Arc::clone(&state.cloud_login_cancel);
    let app_handle = app.clone();

    std::thread::spawn(move || {
        watcher.log("INFO", "Initiating Google OAuth login flow in browser...");
        let outcome = crate::cloud_sync::start_google_login(&url, &key, Some(&login_cancel));
        login_busy.store(false, Ordering::SeqCst);

        let dummy_handle = crate::cloud_sync::SyncWorkerHandle {
            tx: sync_tx.clone(),
            state: Arc::clone(&sync_state),
        };

        match outcome {
            Ok(auth_res) => {
                let cfg_clone = {
                    let mut cfg = config.lock().unwrap_or_else(|e| e.into_inner());
                    cfg.cloud_auth.access_token = Some(auth_res.access_token.clone());
                    cfg.cloud_auth.refresh_token = Some(auth_res.refresh_token.clone());
                    cfg.cloud_auth.user_id = Some(auth_res.user.id.clone());
                    cfg.cloud_auth.user_email = Some(auth_res.user.email.clone());
                    cfg.save();
                    cfg.clone()
                };

                if let Some(ref cloud_settings) = auth_res.user.settings {
                    let mut settings_changed = false;
                    {
                        let mut cfg = config.lock().unwrap_or_else(|e| e.into_inner());
                        if cfg.apply_cloud_settings(cloud_settings) {
                            watcher.set_main_account_uids(cfg.main_account_uids.clone());
                            watcher.set_ignore_non_main_reports(cfg.ignore_non_main_reports);
                            cfg.save();
                            settings_changed = true;
                        }
                    }
                    if settings_changed {
                        watcher.log("SUCCESS", "Restored cloud user settings");
                        let _ = app_handle.emit("watcher://updated", ());
                    }
                } else {
                    let (u, k) = cfg_clone.cloud_auth.get_credentials();
                    if let Some(ref tok) = cfg_clone.cloud_auth.access_token {
                        let settings = cfg_clone.extract_cloud_settings();
                        let _ = crate::cloud_sync::upload_user_settings(
                            &u,
                            &k,
                            tok,
                            &settings,
                            Some(std::time::Duration::from_secs(10)),
                        );
                    }
                }
                if let Ok(mut s) = sync_state.write() {
                    s.last_error = None;
                }
                let _ = sync_tx.send(crate::cloud_sync::SyncCommand::UpdateConfig(
                    cfg_clone.cloud_auth.clone(),
                ));
                let _ = sync_tx.send(crate::cloud_sync::SyncCommand::SyncNow(None));
                watcher.log("SUCCESS", "Google OAuth login successful!");
                let _ = app_handle.emit(
                    "cloud://updated",
                    get_cloud_status_from_parts(&watcher, &cfg_clone, &dummy_handle, false),
                );
            }
            Err(e) => {
                let was_cancelled = login_cancel.load(Ordering::SeqCst) || e.contains("hủy");
                if was_cancelled {
                    if let Ok(mut s) = sync_state.write() {
                        s.last_error = None;
                    }
                    watcher.log("INFO", "Google OAuth login cancelled by user");
                } else {
                    let err_msg = format!("Google OAuth login failed: {}", e);
                    if let Ok(mut s) = sync_state.write() {
                        s.last_error = Some(err_msg.clone());
                    }
                    watcher.log("ERROR", &err_msg);
                }
                let cfg_clone = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let _ = app_handle.emit(
                    "cloud://updated",
                    get_cloud_status_from_parts(&watcher, &cfg_clone, &dummy_handle, false),
                );
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn cloud_logout(app: AppHandle, state: State<'_, TauriAppState>) -> Result<(), String> {
    if let Ok(mut s) = state.sync_worker.state.write() {
        s.new_tokens = None;
        s.last_sync_time = None;
        s.last_error = None;
        s.retry_in_secs = None;
    }
    let auth_clone = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.cloud_auth.logout();
        cfg.save();
        cfg.cloud_auth.clone()
    };
    state
        .watcher
        .send_sync_command(crate::cloud_sync::SyncCommand::UpdateConfig(auth_clone));
    let _ = app.emit("cloud://updated", get_cloud_status_for_state(&state));
    Ok(())
}

#[tauri::command]
pub fn trigger_cloud_push(app: AppHandle, state: State<'_, TauriAppState>) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    if !state
        .watcher
        .send_sync_command(crate::cloud_sync::SyncCommand::SyncNow(Some(tx)))
    {
        return Err("Cloud sync channel unavailable".to_string());
    }

    let _ = app.emit("cloud://updated", get_cloud_status_for_state(&state));

    let watcher = Arc::clone(&state.watcher);
    let config = Arc::clone(&state.config);
    let sync_state = Arc::clone(&state.sync_worker.state);
    let sync_tx = state.sync_worker.tx.clone();
    let login_busy = Arc::clone(&state.cloud_login_busy);
    let app_clone = app.clone();

    std::thread::spawn(move || {
        let (ok, count, err_msg) = match rx.recv_timeout(std::time::Duration::from_secs(30)) {
            Ok(Ok(uploaded)) => {
                watcher.log(
                    "SUCCESS",
                    &format!("Cloud backup complete ({} records uploaded)", uploaded),
                );
                (true, uploaded, None)
            }
            Ok(Err(e)) => {
                let err_str = e.to_string();
                watcher.log("ERROR", &format!("Cloud backup failed: {}", err_str));
                (false, 0, Some(err_str))
            }
            Err(e) => {
                let err_str = format!("Cloud backup timeout: {}", e);
                watcher.log("ERROR", &err_str);
                (false, 0, Some(err_str))
            }
        };
        let handle = crate::cloud_sync::SyncWorkerHandle {
            tx: sync_tx,
            state: sync_state,
        };
        reconcile_sync_worker_config(&handle, &config);
        let cfg = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(ref tok) = cfg.cloud_auth.access_token {
            let (u, k) = cfg.cloud_auth.get_credentials();
            let settings = cfg.extract_cloud_settings();
            let _ = crate::cloud_sync::upload_user_settings(
                &u,
                &k,
                tok,
                &settings,
                Some(std::time::Duration::from_secs(10)),
            );
        }
        let _ = app_clone.emit(
            "cloud://updated",
            get_cloud_status_from_parts(&watcher, &cfg, &handle, login_busy.load(Ordering::SeqCst)),
        );
        let _ = app_clone.emit(
            "cloud://push-result",
            serde_json::json!({
                "success": ok,
                "count": count,
                "error": err_msg,
            }),
        );
    });

    Ok(())
}

#[tauri::command]
pub fn trigger_cloud_pull(app: AppHandle, state: State<'_, TauriAppState>) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    if !state
        .watcher
        .send_sync_command(crate::cloud_sync::SyncCommand::Restore(tx))
    {
        return Err("Cloud sync channel unavailable".to_string());
    }

    let _ = app.emit("cloud://updated", get_cloud_status_for_state(&state));

    let watcher = Arc::clone(&state.watcher);
    let config = Arc::clone(&state.config);
    let sync_state = Arc::clone(&state.sync_worker.state);
    let sync_tx = state.sync_worker.tx.clone();
    let login_busy = Arc::clone(&state.cloud_login_busy);
    let sel_acc = state.selected_account_clone();
    let idle = state.idle_secs();
    let app_clone = app.clone();

    std::thread::spawn(move || {
        let (ok, count, err_msg) = match rx.recv_timeout(std::time::Duration::from_secs(60)) {
            Ok(Ok(cnt)) => {
                watcher.reload_vault();
                watcher.log("SUCCESS", &format!("Cloud pull restored {} records", cnt));
                let _ = app_clone.emit("watcher://updated", ());
                let cfg_snap = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let overlay_payload = get_overlay_payload_internal(
                    &watcher,
                    &cfg_snap,
                    sel_acc.as_deref(),
                    idle,
                );
                let _ = app_clone.emit("overlay://updated", overlay_payload);
                (true, cnt, None)
            }
            Ok(Err(e)) => {
                let err_str = e.to_string();
                watcher.log("ERROR", &format!("Cloud pull error: {}", err_str));
                (false, 0, Some(err_str))
            }
            Err(e) => {
                let err_str = format!("Cloud pull timeout: {}", e);
                watcher.log("ERROR", &err_str);
                (false, 0, Some(err_str))
            }
        };
        let handle = crate::cloud_sync::SyncWorkerHandle {
            tx: sync_tx,
            state: sync_state,
        };
        reconcile_sync_worker_config(&handle, &config);
        let cfg = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(ref tok) = cfg.cloud_auth.access_token {
            let (u, k) = cfg.cloud_auth.get_credentials();
            if let Ok(Some(cloud_settings)) = crate::cloud_sync::fetch_user_settings(
                &u,
                &k,
                tok,
                Some(std::time::Duration::from_secs(10)),
            ) {
                let mut changed = false;
                {
                    let mut cfg_guard = config.lock().unwrap_or_else(|e| e.into_inner());
                    if cfg_guard.apply_cloud_settings(&cloud_settings) {
                        watcher.set_main_account_uids(cfg_guard.main_account_uids.clone());
                        watcher.set_ignore_non_main_reports(cfg_guard.ignore_non_main_reports);
                        cfg_guard.save();
                        changed = true;
                    }
                }
                if changed {
                    watcher.log("SUCCESS", "Restored user settings from Cloud");
                    let _ = app_clone.emit("watcher://updated", ());
                }
            }
        }
        let _ = app_clone.emit(
            "cloud://updated",
            get_cloud_status_from_parts(&watcher, &cfg, &handle, login_busy.load(Ordering::SeqCst)),
        );
        let _ = app_clone.emit(
            "cloud://pull-result",
            serde_json::json!({
                "success": ok,
                "count": count,
                "error": err_msg,
            }),
        );
    });
    Ok(())
}

#[tauri::command]
pub fn set_cloud_auto_sync(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    enabled: bool,
) -> Result<(), String> {
    set_cloud_config(app, state, Some(enabled), None, None, None)
}

#[tauri::command]
pub fn set_cloud_config(
    app: AppHandle,
    state: State<'_, TauriAppState>,
    auto_backup: Option<bool>,
    backup_interval_minutes: Option<u32>,
    backup_on_exit: Option<bool>,
    stay_login: Option<bool>,
) -> Result<(), String> {
    let auth_clone = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ab) = auto_backup {
            cfg.cloud_auth.auto_backup = ab;
        }
        if let Some(interval) = backup_interval_minutes {
            cfg.cloud_auth.backup_interval_minutes = interval.clamp(5, 1440);
        }
        if let Some(boe) = backup_on_exit {
            cfg.cloud_auth.backup_on_exit = boe;
        }
        if let Some(sl) = stay_login {
            cfg.cloud_auth.stay_login = sl;
        }
        cfg.save();
        cfg.cloud_auth.clone()
    };
    state
        .watcher
        .send_sync_command(crate::cloud_sync::SyncCommand::UpdateConfig(auth_clone));
    let _ = app.emit("cloud://updated", get_cloud_status_for_state(&state));
    Ok(())
}

#[tauri::command]
pub fn set_autostart(
    state: State<'_, TauriAppState>,
    enabled: bool,
    minimized: Option<bool>,
) -> Result<bool, String> {
    let min_val = {
        let cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        minimized.unwrap_or(cfg.autostart_minimized)
    };
    crate::autostart::set_autostart(enabled, min_val).map_err(|e| e.to_string())?;
    let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
    cfg.autostart = enabled;
    cfg.autostart_minimized = min_val;
    cfg.save();
    Ok(enabled)
}

#[tauri::command]
pub fn window_minimize_to_tray(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn window_minimize(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
    Ok(())
}

#[tauri::command]
pub fn window_maximize(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_maximized().unwrap_or(false) {
            let _ = win.unmaximize();
        } else {
            let _ = win.maximize();
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn check_for_updates() -> Result<crate::updater::UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let current_version = env!("CARGO_PKG_VERSION");
        crate::updater::check_for_updates(current_version)
    })
    .await
    .map_err(|e| format!("Update check task failed: {}", e))?
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    download_url: String,
    is_installer: bool,
    sha256_url: Option<String>,
    asset_name: Option<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::updater::download_and_apply_update(
            &app,
            &download_url,
            is_installer,
            sha256_url.as_deref(),
            asset_name.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("Update install task failed: {}", e))?
}

#[tauri::command]
pub fn window_close(app: AppHandle, state: State<'_, TauriAppState>) -> Result<(), String> {
    let close_behavior = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .close_behavior;
    match close_behavior {
        CloseBehavior::Tray => {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.hide();
            }
        }
        CloseBehavior::Close => {
            crate::tauri_app::shutdown_app_gracefully(&app);
        }
    }
    Ok(())
}
