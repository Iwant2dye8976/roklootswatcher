mod filtering;
mod runner;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use chrono::NaiveDate;

use crate::loot_catalog::LootCatalog;
use crate::model::{AppLanguage, BattleRecord, FilterMode, Statistics};
use crate::vault::MailVault;

pub const DEFAULT_MAIL_DIR: &str =
    r"C:\Program Files (x86)\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache";

pub fn probe_candidate_is_mailcache(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let is_mailcache = path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("mailcache"));
    let parent_is_save = path
        .parent()
        .and_then(|p| p.file_name())
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("save"));
    is_mailcache && parent_is_save
}

#[cfg(windows)]
fn find_running_rok_mailcache() -> Option<PathBuf> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

    let hwnd = crate::overlay_tracker::find_rok_window()?;
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }

        if let Some(exe_path) = crate::overlay_tracker::get_process_exe_path(pid) {
            if let Some(parent) = exe_path.parent() {
                let candidate = parent.join("save").join("mailcache");
                if probe_candidate_is_mailcache(&candidate) {
                    return Some(candidate);
                }
                if let Some(grandparent) = parent.parent() {
                    let candidate2 = grandparent.join("save").join("mailcache");
                    if probe_candidate_is_mailcache(&candidate2) {
                        return Some(candidate2);
                    }
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn find_running_rok_mailcache() -> Option<PathBuf> {
    None
}

pub(crate) fn probe_directory_tree(dir: &Path, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return None,
    };

    for entry in entries.flatten() {
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if !file_type.is_dir() {
            continue;
        }

        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let name_lower = name_str.to_lowercase();

        if name_lower.starts_with('$')
            || name_lower == "windows"
            || name_lower == "system volume information"
            || name_lower == "recovery"
            || name_lower == "msocache"
            || name_lower == "users"
            || name_lower == "programdata"
            || name_lower == "node_modules"
            || name_lower == ".git"
        {
            continue;
        }

        let child_path = entry.path();

        if name_lower.contains("rise of kingdoms") {
            let direct_cache = child_path.join("save").join("mailcache");
            if probe_candidate_is_mailcache(&direct_cache) {
                return Some(direct_cache);
            }
            let game_cache = child_path
                .join("Rise of Kingdoms Game")
                .join("save")
                .join("mailcache");
            if probe_candidate_is_mailcache(&game_cache) {
                return Some(game_cache);
            }
        }

        if max_depth > 1 {
            if let Some(found) = probe_directory_tree(&child_path, max_depth - 1) {
                return Some(found);
            }
        }
    }

    None
}

pub fn scan_drive_candidates() -> Option<PathBuf> {
    for drive in 'C'..='Z' {
        let drive_root = format!(r"{}:\", drive);
        let root_path = Path::new(&drive_root);
        if !root_path.is_dir() {
            continue;
        }

        let fixed_candidates = [
            format!(r"{}:\Program Files (x86)\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache", drive),
            format!(r"{}:\Program Files\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache", drive),
            format!(r"{}:\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache", drive),
            format!(r"{}:\Games\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache", drive),
            format!(r"{}:\Game\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache", drive),
            format!(r"{}:\ROK\Rise of Kingdoms Game\save\mailcache", drive),
        ];

        for cand_str in &fixed_candidates {
            let cand = PathBuf::from(cand_str);
            if probe_candidate_is_mailcache(&cand) {
                return Some(cand);
            }
        }

        let games_dir = PathBuf::from(format!(r"{}:\Games", drive));
        if games_dir.is_dir() {
            if let Some(found) = probe_directory_tree(&games_dir, 2) {
                return Some(found);
            }
        }

        if let Some(found) = probe_directory_tree(root_path, 2) {
            return Some(found);
        }
    }
    None
}

pub fn scan_for_mailcache() -> Option<PathBuf> {
    if let Ok(env_val) = std::env::var("ROK_MAIL_DIR") {
        let clean_val = env_val.trim().trim_matches('"');
        let p = PathBuf::from(clean_val);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Some(p) = find_running_rok_mailcache() {
        return Some(p);
    }
    if let Some(p) = scan_drive_candidates() {
        return Some(p);
    }
    None
}

pub fn detect_default_mail_dir() -> PathBuf {
    scan_for_mailcache().unwrap_or_else(|| PathBuf::from(DEFAULT_MAIL_DIR))
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum WatcherStatus {
    Running(String),
    Scanning(String),
    Stopped(String),
    Error(String),
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum WatcherUiEvent {
    Log {
        level: String,
        message: String,
    },
    StatusChanged(WatcherStatus),
    StatsUpdated {
        stats: Statistics,
        active_count: usize,
    },
    MailDetected {
        target: String,
        damage_pct: i32,
        tier: i32,
        is_new: bool,
        loot_summary: String,
    },
    BatchImported {
        new_count: usize,
    },
}

pub(super) type CachedRecords = Option<(u64, Arc<Vec<BattleRecord>>)>;

pub struct RoKMailWatcher {
    mail_dir: Arc<RwLock<PathBuf>>,
    out_dir: Arc<RwLock<PathBuf>>,
    mode: Arc<RwLock<FilterMode>>,
    language: Arc<RwLock<AppLanguage>>,

    start_date: Arc<RwLock<Option<NaiveDate>>>,
    end_date: Arc<RwLock<Option<NaiveDate>>>,
    days: Arc<RwLock<Option<u32>>>,
    selected_account: Arc<RwLock<Option<String>>>,
    main_account_uids: Arc<RwLock<Vec<String>>>,
    ignore_non_main_reports: Arc<AtomicBool>,

    active_records: Arc<RwLock<Arc<Vec<BattleRecord>>>>,
    cached_all_records: Arc<RwLock<CachedRecords>>,
    stats: Arc<RwLock<Statistics>>,
    catalog: Arc<LootCatalog>,
    pub(crate) vault: Arc<RwLock<MailVault>>,

    vault_dirty: Arc<AtomicBool>,
    has_unbacked_cloud_data: Arc<AtomicBool>,
    last_vault_mutation: Arc<Mutex<Instant>>,

    is_watching: Arc<RwLock<bool>>,
    is_scanning: Arc<RwLock<bool>>,

    ui_sender: Sender<WatcherUiEvent>,
    stop_signal: Arc<Mutex<Option<Sender<()>>>>,
    sync_tx: Arc<Mutex<Option<Sender<crate::cloud_sync::SyncCommand>>>>,
}

pub type Watcher = RoKMailWatcher;

impl RoKMailWatcher {
    pub fn new(
        mail_dir: Option<PathBuf>,
        out_dir: Option<PathBuf>,
        mode: FilterMode,
        catalog: LootCatalog,
        ui_sender: Sender<WatcherUiEvent>,
    ) -> Self {
        let m_dir = mail_dir.unwrap_or_else(detect_default_mail_dir);
        let o_dir = out_dir.unwrap_or_else(|| {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        });

        let vault = MailVault::new(&o_dir);
        let watcher = Self {
            mail_dir: Arc::new(RwLock::new(m_dir)),
            out_dir: Arc::new(RwLock::new(o_dir)),
            mode: Arc::new(RwLock::new(mode)),
            language: Arc::new(RwLock::new(AppLanguage::default())),

            start_date: Arc::new(RwLock::new(None)),
            end_date: Arc::new(RwLock::new(None)),
            days: Arc::new(RwLock::new(None)),
            selected_account: Arc::new(RwLock::new(None)),
            main_account_uids: Arc::new(RwLock::new(Vec::new())),
            ignore_non_main_reports: Arc::new(AtomicBool::new(true)),

            active_records: Arc::new(RwLock::new(Arc::new(Vec::new()))),
            cached_all_records: Arc::new(RwLock::new(None)),
            stats: Arc::new(RwLock::new(Statistics::default())),
            catalog: Arc::new(catalog),
            vault: Arc::new(RwLock::new(vault)),

            vault_dirty: Arc::new(AtomicBool::new(false)),
            has_unbacked_cloud_data: Arc::new(AtomicBool::new(false)),
            last_vault_mutation: Arc::new(Mutex::new(Instant::now())),

            is_watching: Arc::new(RwLock::new(false)),
            is_scanning: Arc::new(RwLock::new(false)),

            ui_sender,
            stop_signal: Arc::new(Mutex::new(None)),
            sync_tx: Arc::new(Mutex::new(None)),
        };

        watcher.recompute_filtered_records_and_stats();
        watcher
    }

    pub fn set_sync_channel(&self, tx: Sender<crate::cloud_sync::SyncCommand>) {
        if let Ok(mut lock) = self.sync_tx.lock() {
            *lock = Some(tx);
        }
    }

    pub fn send_sync_command(&self, cmd: crate::cloud_sync::SyncCommand) -> bool {
        if let Ok(lock) = self.sync_tx.lock() {
            if let Some(tx) = &*lock {
                return tx.send(cmd).is_ok();
            }
        }
        false
    }

    pub fn process_mail_file(&self, path: &Path) {
        self.process_file_async(path);
    }

    fn notify_sync_trigger(&self) {
        if let Ok(lock) = self.sync_tx.lock() {
            if let Some(tx) = &*lock {
                let _ = tx.send(crate::cloud_sync::SyncCommand::TriggerDelta);
            }
        }
    }

    pub fn set_language(&self, lang: AppLanguage) {
        *self.language.write().unwrap_or_else(|e| e.into_inner()) = lang;
    }

    pub fn get_language(&self) -> AppLanguage {
        *self.language.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get_vault_total_count(&self) -> usize {
        self.vault.read().unwrap_or_else(|e| e.into_inner()).total_count()
    }

    #[allow(dead_code)]
    pub fn get_vault_file_path(&self) -> PathBuf {
        self.vault.read().unwrap_or_else(|e| e.into_inner()).get_vault_file().to_path_buf()
    }

    #[allow(dead_code)]
    pub fn reload_vault(&self) {
        let out_dir = self.out_dir.read().unwrap_or_else(|e| e.into_inner()).clone();
        let new_vault = crate::vault::MailVault::new(&out_dir);
        *self.vault.write().unwrap_or_else(|e| e.into_inner()) = new_vault;
        self.recompute_filtered_records_and_stats();
    }

    pub fn clean_binary_vault(&self) -> Result<(usize, u64), String> {
        self.vault.read().unwrap_or_else(|e| e.into_inner()).clean_binary_vault()
    }

    pub fn get_vault_binary_dir(&self) -> PathBuf {
        self.vault.read().unwrap_or_else(|e| e.into_inner()).get_binary_dir().to_path_buf()
    }

    pub fn export_vault_json(&self) -> Result<String, String> {
        self.vault.read().unwrap_or_else(|e| e.into_inner()).export_vault_json()
    }

    pub fn import_vault_json(&self, json: &str) -> Result<usize, String> {
        let mut v = self.vault.write().unwrap_or_else(|e| e.into_inner());
        v.import_records_from_json(json)
    }

    pub fn get_mail_dir(&self) -> PathBuf {
        self.mail_dir.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_mode(&self) -> FilterMode {
        *self.mode.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_watching(&self) -> bool {
        *self.is_watching.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_scanning(&self) -> bool {
        *self.is_scanning.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_observer_running(&self) -> bool {
        self.stop_signal.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn log(&self, level: &str, msg: &str) {
        let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
        let formatted = format!("[{}] [{}] {}", timestamp, level, msg);
        println!("{}", formatted);
        let _ = self.ui_sender.send(WatcherUiEvent::Log {
            level: level.to_string(),
            message: formatted,
        });
    }

    pub fn set_status(&self, status: WatcherStatus) {
        let _ = self.ui_sender.send(WatcherUiEvent::StatusChanged(status));
    }

    pub fn set_mail_dir(&self, new_dir: PathBuf) {
        let was_watching = self.is_watching();
        if was_watching {
            self.stop();
        }
        *self.mail_dir.write().unwrap_or_else(|e| e.into_inner()) = new_dir.clone();
        let msg = match self.get_language() {
            AppLanguage::Vietnamese => format!("Đã chuyển thư mục theo dõi sang: {}", new_dir.display()),
            AppLanguage::English => format!("Switched watch directory to: {}", new_dir.display()),
        };
        self.log("INFO", &msg);
        self.start(true);
    }

    pub fn invalidate_records_cache(&self) {
        *self.cached_all_records.write().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn get_or_load_all_records(&self) -> Arc<Vec<BattleRecord>> {
        let v_version = {
            let vault = self.vault.read().unwrap_or_else(|e| e.into_inner());
            vault.version()
        };

        {
            let cached_guard = self.cached_all_records.read().unwrap_or_else(|e| e.into_inner());
            if let Some((ver, records)) = &*cached_guard {
                if *ver == v_version {
                    return Arc::clone(records);
                }
            }
        }

        let fresh = {
            let vault = self.vault.read().unwrap_or_else(|e| e.into_inner());
            Arc::new(vault.get_records())
        };
        *self.cached_all_records.write().unwrap_or_else(|e| e.into_inner()) = Some((v_version, Arc::clone(&fresh)));
        fresh
    }


    pub fn get_active_count(&self) -> usize {
        self.active_records.read().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn mark_vault_dirty(&self) {
        self.vault_dirty.store(true, Ordering::SeqCst);
        self.has_unbacked_cloud_data.store(true, Ordering::SeqCst);
        if let Ok(mut t) = self.last_vault_mutation.lock() {
            *t = Instant::now();
        }
    }

    pub fn has_unbacked_cloud_data(&self) -> bool {
        self.has_unbacked_cloud_data.load(Ordering::SeqCst)
    }

    pub fn set_cloud_clean(&self) {
        self.has_unbacked_cloud_data.store(false, Ordering::SeqCst);
    }

    pub fn mark_cloud_dirty(&self) {
        self.has_unbacked_cloud_data.store(true, Ordering::SeqCst);
    }

    pub fn set_cloud_unbacked(&self, unbacked: bool) {
        self.has_unbacked_cloud_data.store(unbacked, Ordering::SeqCst);
    }

    pub fn flush_vault_if_dirty(&self) {
        if self.vault_dirty.swap(false, Ordering::SeqCst) {
            let v = self.vault.read().unwrap_or_else(|e| e.into_inner());
            let save_res = v.save_to_disk();
            drop(v);

            if let Err(e) = save_res {
                self.vault_dirty.store(true, Ordering::SeqCst);
                let err_msg = match self.get_language() {
                    AppLanguage::Vietnamese => format!("Lỗi lưu vault vào đĩa: {}", e),
                    AppLanguage::English => format!("Error saving vault to disk: {}", e),
                };
                self.log("ERROR", &err_msg);
            }
        }
    }

    pub fn check_and_flush_vault_debounce(&self, debounce_delay: Duration) {
        if self.vault_dirty.load(Ordering::Relaxed) {
            let should_flush = if let Ok(t) = self.last_vault_mutation.lock() {
                t.elapsed() >= debounce_delay
            } else {
                false
            };

            if should_flush {
                self.flush_vault_if_dirty();
            }
        }
    }

    pub fn get_stats(&self) -> Statistics {
        self.stats.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_date_range_label(&self) -> String {
        let s = *self.start_date.read().unwrap_or_else(|e| e.into_inner());
        let e = *self.end_date.read().unwrap_or_else(|e| e.into_inner());
        let d = *self.days.read().unwrap_or_else(|e| e.into_inner());
        let lang = self.get_language();

        let today_vn = crate::analyzer::current_date_vn();
        let yest_vn = today_vn - chrono::Duration::try_days(1).unwrap_or_else(|| chrono::Duration::days(1));

        match (s, e) {
            (Some(s_d), Some(e_d)) => {
                if s_d == e_d {
                    if s_d == today_vn {
                        match lang {
                            AppLanguage::Vietnamese => format!("Hôm nay ({})", s_d),
                            AppLanguage::English => format!("Today ({})", s_d),
                        }
                    } else if s_d == yest_vn {
                        match lang {
                            AppLanguage::Vietnamese => format!("Hôm qua ({})", s_d),
                            AppLanguage::English => format!("Yesterday ({})", s_d),
                        }
                    } else {
                        match lang {
                            AppLanguage::Vietnamese => format!("Ngày {}", s_d),
                            AppLanguage::English => format!("Date {}", s_d),
                        }
                    }
                } else {
                    match lang {
                        AppLanguage::Vietnamese => format!("Từ {} đến {}", s_d, e_d),
                        AppLanguage::English => format!("From {} to {}", s_d, e_d),
                    }
                }
            }
            (Some(s_d), None) => match lang {
                AppLanguage::Vietnamese => format!("Từ {} đến nay", s_d),
                AppLanguage::English => format!("From {} to present", s_d),
            },
            (None, Some(e_d)) => match lang {
                AppLanguage::Vietnamese => format!("Đến ngày {}", e_d),
                AppLanguage::English => format!("Until date {}", e_d),
            },
            (None, None) => {
                if let Some(days) = d {
                    if days == 1 {
                        match lang {
                            AppLanguage::Vietnamese => format!("Hôm nay ({})", today_vn),
                            AppLanguage::English => format!("Today ({})", today_vn),
                        }
                    } else {
                        match lang {
                            AppLanguage::Vietnamese => format!("{} ngày gần nhất", days),
                            AppLanguage::English => format!("Last {} days", days),
                        }
                    }
                } else {
                    match lang {
                        AppLanguage::Vietnamese => "Tất cả thời gian".to_string(),
                        AppLanguage::English => "All time".to_string(),
                    }
                }
            }
        }
    }

    pub fn set_date_filter(
        &self,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
        days: Option<u32>,
    ) {
        *self.start_date.write().unwrap_or_else(|e| e.into_inner()) = start_date;
        *self.end_date.write().unwrap_or_else(|e| e.into_inner()) = end_date;
        *self.days.write().unwrap_or_else(|e| e.into_inner()) = days;

        let (_, active_cnt) = self.recompute_filtered_records_and_stats();

        let msg = match self.get_language() {
            AppLanguage::Vietnamese => format!(
                "Đã áp dụng lọc ngày: {} ({} trận)",
                self.get_date_range_label(),
                active_cnt
            ),
            AppLanguage::English => format!(
                "Applied date filter: {} ({} records)",
                self.get_date_range_label(),
                active_cnt
            ),
        };
        self.log("INFO", &msg);
    }
}

#[cfg(windows)]
pub fn trim_memory_working_set() {
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn SetProcessWorkingSetSize(
                hProcess: isize,
                dwMinimumWorkingSetSize: usize,
                dwMaximumWorkingSetSize: usize,
            ) -> i32;
        }
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[cfg(not(windows))]
pub fn trim_memory_working_set() {}

