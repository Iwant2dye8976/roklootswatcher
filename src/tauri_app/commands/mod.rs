pub mod actions;
pub mod queries;

pub use queries::{
    build_pinned_chips, classify_inventory_tab, get_overlay_payload_internal,
    query_battles_from_slice, query_inventory_from_stats, resolve_date_filter,
    sum_pinned_catalog_item,
};

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::model::{
    AppConfig, AppLanguage, DateFilterPreset, FilterMode, SpeedupUnit,
};
use crate::tauri_app::dto::*;
use crate::watcher::RoKMailWatcher;

pub struct TrayMenuItems {
    pub show: tauri::menu::MenuItem<tauri::Wry>,
    pub rescan: tauri::menu::MenuItem<tauri::Wry>,
    pub toggle: tauri::menu::MenuItem<tauri::Wry>,
    pub quit: tauri::menu::MenuItem<tauri::Wry>,
}

pub fn tray_menu_labels(
    lang: AppLanguage,
    is_watching: bool,
) -> (&'static str, &'static str, &'static str, &'static str) {
    match (lang, is_watching) {
        (AppLanguage::Vietnamese, true) => (
            "Mở cửa sổ chính",
            "Quét lại thư",
            "Tạm dừng theo dõi",
            "Thoát ứng dụng",
        ),
        (AppLanguage::Vietnamese, false) => (
            "Mở cửa sổ chính",
            "Quét lại thư",
            "Tiếp tục theo dõi",
            "Thoát ứng dụng",
        ),
        (AppLanguage::English, true) => (
            "Open Main Window",
            "Rescan Mail",
            "Pause Watching",
            "Exit Application",
        ),
        (AppLanguage::English, false) => (
            "Open Main Window",
            "Rescan Mail",
            "Resume Watching",
            "Exit Application",
        ),
    }
}

pub struct TauriAppState {
    pub watcher: Arc<RoKMailWatcher>,
    pub config: Arc<std::sync::Mutex<AppConfig>>,
    pub sync_worker: crate::cloud_sync::SyncWorkerHandle,
    pub cloud_login_busy: Arc<AtomicBool>,
    pub cloud_login_cancel: Arc<AtomicBool>,
    pub last_mail_arrival: Arc<std::sync::Mutex<std::time::Instant>>,
    pub tray_items: std::sync::Mutex<Option<TrayMenuItems>>,
    pub selected_mode: std::sync::Mutex<FilterMode>,
    pub selected_date_preset: std::sync::Mutex<DateFilterPreset>,
    pub date_from: std::sync::Mutex<String>,
    pub date_to: std::sync::Mutex<String>,
    pub selected_account: std::sync::Mutex<Option<String>>,
    pub speedup_unit: std::sync::Mutex<SpeedupUnit>,
    pub single_instance: std::sync::Mutex<Option<crate::single_instance::windows::SingleInstanceGuard>>,
    pub lb_studio: Arc<std::sync::Mutex<crate::lb_studio::LoadedBundle>>,
}

impl TauriAppState {
    pub fn idle_secs(&self) -> u64 {
        self.last_mail_arrival
            .lock()
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0)
    }

    pub fn selected_account_clone(&self) -> Option<String> {
        self.selected_account
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

pub fn reconcile_sync_worker_config(
    sync_worker: &crate::cloud_sync::SyncWorkerHandle,
    config_mutex: &std::sync::Mutex<AppConfig>,
) {
    let (has_tokens, worker_last_sync) = match sync_worker.state.read() {
        Ok(s) => (s.new_tokens.is_some(), s.last_sync_time.clone()),
        Err(_) => return,
    };

    if !has_tokens && worker_last_sync.is_none() {
        return;
    }

    let rotated_tokens = if has_tokens {
        sync_worker
            .state
            .write()
            .ok()
            .and_then(|mut s| s.new_tokens.take())
    } else {
        None
    };

    if rotated_tokens.is_some() || worker_last_sync.is_some() {
        if let Ok(mut cfg) = config_mutex.lock() {
            if !cfg.cloud_auth.is_logged_in() {
                return;
            }
            let mut changed = false;
            if let Some((acc, ref_tok)) = rotated_tokens {
                cfg.cloud_auth.access_token = Some(acc);
                cfg.cloud_auth.refresh_token = Some(ref_tok);
                changed = true;
            }
            if let Some(ts) = worker_last_sync {
                if cfg.cloud_auth.last_synced.as_deref() != Some(ts.as_str()) {
                    cfg.cloud_auth.last_synced = Some(ts);
                    changed = true;
                }
            }
            if changed {
                cfg.save();
            }
        }
    }
}

pub fn get_cloud_status_from_parts(
    watcher: &RoKMailWatcher,
    cfg: &AppConfig,
    sync_worker: &crate::cloud_sync::SyncWorkerHandle,
    login_in_progress: bool,
) -> CloudStatusDto {
    let auth = &cfg.cloud_auth;
    let logged_in = auth.is_logged_in();
    let email = auth.user_email.clone();

    let (is_syncing, is_restoring, worker_last_sync, sync_error) = sync_worker
        .state
        .read()
        .map(|s| {
            (
                s.is_syncing,
                s.is_restoring,
                s.last_sync_time.clone(),
                s.last_error.clone(),
            )
        })
        .unwrap_or((false, false, None, None));

    let last_sync_time = worker_last_sync.or_else(|| auth.last_synced.clone());
    let pending = if logged_in {
        watcher
            .vault
            .read()
            .ok()
            .and_then(|v| v.get_sync_counts().ok())
            .map(|(_, unsynced)| unsynced)
            .unwrap_or(0)
    } else {
        0
    };

    CloudStatusDto {
        logged_in,
        email,
        last_sync_time,
        pending_count: pending,
        is_syncing,
        is_restoring,
        sync_error,
        auto_sync: auth.auto_backup,
        backup_interval_minutes: auth.clamped_interval_minutes(),
        backup_on_exit: auth.backup_on_exit,
        stay_login: auth.stay_login,
        login_in_progress,
    }
}

pub fn get_cloud_status_for_state(state: &TauriAppState) -> CloudStatusDto {
    reconcile_sync_worker_config(&state.sync_worker, &state.config);
    let cfg = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let login_busy = state.cloud_login_busy.load(Ordering::SeqCst);
    get_cloud_status_from_parts(&state.watcher, &cfg, &state.sync_worker, login_busy)
}

pub(super) fn exe_base_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

pub(super) fn write_atomic_str(path: &std::path::Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_name = format!(
        "{}.tmp",
        path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "export".to_string())
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        f.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    if std::fs::rename(&tmp_path, path).is_err() {
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp_path, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            e.to_string()
        })?;
    }
    Ok(())
}

pub(crate) fn sync_settings_to_cloud_async(cfg: &crate::model::AppConfig) {
    if !cfg.cloud_auth.is_logged_in() {
        return;
    }
    if let Some(tok) = cfg.cloud_auth.access_token.clone() {
        let (url, key) = cfg.cloud_auth.get_credentials();
        let settings = cfg.extract_cloud_settings();
        std::thread::spawn(move || {
            let _ = crate::cloud_sync::upload_user_settings(
                &url,
                &key,
                &tok,
                &settings,
                Some(std::time::Duration::from_secs(10)),
            );
        });
    }
}
