use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher as NotifyWatcher};

use crate::classifier::{classify_mail, extract_motte_details};
use crate::lilith_stream::{decode_mail_bytes_with_header, decode_mail_file_with_header};
use crate::model::{AppLanguage, BattleRecord};
use crate::vault::read_file_shared;
use super::{trim_memory_working_set, RoKMailWatcher, WatcherStatus, WatcherUiEvent};

impl RoKMailWatcher {
    pub fn start(&self, initial_scan: bool) {
        if *self.is_watching.read().unwrap_or_else(|e| e.into_inner()) {
            return;
        }

        let dir = self.get_mail_dir();
        if !dir.is_dir() {
            let (warn_msg, status_msg) = match self.get_language() {
                AppLanguage::Vietnamese => (
                    format!("Thư mục mailcache không tồn tại: {}", dir.display()),
                    format!("Không tìm thấy: {}", dir.display()),
                ),
                AppLanguage::English => (
                    format!("Mailcache directory does not exist: {}", dir.display()),
                    format!("Not found: {}", dir.display()),
                ),
            };
            self.log("WARN", &warn_msg);
            self.set_status(WatcherStatus::Stopped(status_msg));
            return;
        }

        *self.is_watching.write().unwrap_or_else(|e| e.into_inner()) = true;

        if initial_scan {
            if !self.start_observer() {
                return;
            }

            *self.is_scanning.write().unwrap_or_else(|e| e.into_inner()) = true;
            let (scan_status, scan_start) = match self.get_language() {
                AppLanguage::Vietnamese => (
                    "Đang quét và đồng bộ kho lưu trữ Vault...".to_string(),
                    format!("Bắt đầu quét thư mục game: {} (Chế độ: {})", dir.display(), self.get_mode().as_str()),
                ),
                AppLanguage::English => (
                    "Scanning and synchronizing Vault archive...".to_string(),
                    format!("Started scanning game directory: {} (Mode: {})", dir.display(), self.get_mode().as_str()),
                ),
            };
            self.set_status(WatcherStatus::Scanning(scan_status));
            self.log("INFO", &scan_start);

            let self_clone = self.clone_handle();
            thread::spawn(move || {
                self_clone.execute_scan(false);
            });
        } else {
            self.start_observer();
        }
    }

    pub fn stop(&self) {
        self.flush_vault_if_dirty();

        if let Some(stop_tx) = self.stop_signal.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = stop_tx.send(());
        }

        if !*self.is_watching.read().unwrap_or_else(|e| e.into_inner()) {
            return;
        }

        trim_memory_working_set();

        *self.is_watching.write().unwrap_or_else(|e| e.into_inner()) = false;
        let (status_msg, log_msg) = match self.get_language() {
            AppLanguage::Vietnamese => ("Đã dừng theo dõi".to_string(), "Đã tạm dừng theo dõi thư mục mailcache"),
            AppLanguage::English => ("Watching stopped".to_string(), "Paused watching mailcache directory"),
        };
        self.set_status(WatcherStatus::Stopped(status_msg));
        self.log("INFO", log_msg);
    }

    pub fn rescan(&self) {
        let self_clone = self.clone_handle();
        thread::spawn(move || {
            self_clone.run_initial_scan(false);
        });
    }

    pub fn rescan_force(&self) {
        let self_clone = self.clone_handle();
        thread::spawn(move || {
            self_clone.run_initial_scan(true);
        });
    }

    fn run_initial_scan(&self, force_all: bool) {
        if *self.is_scanning.read().unwrap_or_else(|e| e.into_inner()) {
            return;
        }
        *self.is_scanning.write().unwrap_or_else(|e| e.into_inner()) = true;

        let mail_dir = self.get_mail_dir();
        let mode = self.get_mode();
        let lang = self.get_language();
        let (scan_status, scan_start) = match lang {
            AppLanguage::Vietnamese => (
                "Đang quét và đồng bộ kho lưu trữ Vault...".to_string(),
                format!("Bắt đầu quét thư mục game: {} (Chế độ: {})", mail_dir.display(), mode.as_str()),
            ),
            AppLanguage::English => (
                "Scanning and synchronizing Vault archive...".to_string(),
                format!("Started scanning game directory: {} (Mode: {})", mail_dir.display(), mode.as_str()),
            ),
        };
        self.set_status(WatcherStatus::Scanning(scan_status));
        self.log("INFO", &scan_start);

        self.execute_scan(force_all);
    }

    fn execute_scan(&self, force_all: bool) {
        let mail_dir = self.get_mail_dir();
        let _mode = self.get_mode();
        let vault_dir = self.get_vault_binary_dir();
        let _ = std::fs::create_dir_all(&vault_dir);

        let lang = self.get_language();

        let mut all_files_map = HashMap::new();

        if let Ok(entries) = std::fs::read_dir(&mail_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if fname.starts_with("Persistent.Mail.") {                        all_files_map.insert(fname, p);
                    }
                }
            }
        }

        if let Ok(entries) = std::fs::read_dir(&vault_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if fname.starts_with("Persistent.Mail.") {
                        all_files_map.entry(fname).or_insert(p);
                    }
                }
            }
        }

        let total_cache_files = all_files_map.len();
        let cache_msg = match lang {
            AppLanguage::Vietnamese => format!("Tìm thấy tổng cộng {} file thư nhị phân (gồm cả trong mailcache & kho vault).", total_cache_files),
            AppLanguage::English => format!("Found {} binary mail files total (including mailcache & vault).", total_cache_files),
        };
        self.log("INFO", &cache_msg);

        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();

        let (files_to_decode, skipped_count): (Vec<PathBuf>, usize) = if force_all {
            (all_files_map.into_values().collect(), 0)
        } else {
            let fast_skip = self
                .vault
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .load_fast_skip_index();
            let clean_main_uids: Vec<&str> = if ignore_non_main && !main_uids.is_empty() {
                main_uids
                    .iter()
                    .map(|u| u.strip_prefix("player_").unwrap_or(u).trim())
                    .collect()
            } else {
                Vec::new()
            };
            let mut to_decode = Vec::with_capacity(all_files_map.len());
            let mut skipped = 0;
            for (fname, p) in all_files_map {
                if fast_skip.should_skip(&fname, &clean_main_uids) {
                    skipped += 1;
                } else {
                    to_decode.push(p);
                }
            }
            (to_decode, skipped)
        };

        if skipped_count > 0 {
            let skip_msg = match lang {
                AppLanguage::Vietnamese => format!(
                    "Fast-Skip: Đã bỏ qua {} file thư đã đồng bộ trong Vault (0 MB RAM, 0 ms I/O).",
                    skipped_count
                ),
                AppLanguage::English => format!(
                    "Fast-Skip: Skipped {} mail files already synchronized in Vault (0 MB RAM, 0 ms I/O).",
                    skipped_count
                ),
            };
            self.log("INFO", &skip_msg);
        }

        let new_files_count = files_to_decode.len();
        if new_files_count > 0 {
            let new_msg = match lang {
                AppLanguage::Vietnamese => format!("Phát hiện {} file thư mới cần giải mã (xử lý theo batch {} file).", new_files_count, crate::lilith_stream::MAIL_DECODE_BATCH_SIZE),
                AppLanguage::English => format!("Detected {} new mail files to decode (processing in batches of {}).", new_files_count, crate::lilith_stream::MAIL_DECODE_BATCH_SIZE),
            };
            self.log("INFO", &new_msg);
        }

        use rayon::prelude::*;
        let catalog = &self.catalog;
        let mut scanned_records: Vec<BattleRecord> = Vec::new();
        let mut ignored_files: Vec<(String, String)> = Vec::new();

        for chunk in files_to_decode.chunks(crate::lilith_stream::MAIL_DECODE_BATCH_SIZE) {
            let chunk_items: Vec<Result<BattleRecord, (String, String)>> = chunk
                .par_iter()
                .filter_map(|fpath| {
                    let fname = fpath.file_name()?.to_string_lossy();
                    let decoded = decode_mail_file_with_header(fpath).ok()?;
                    let header_hex = decoded.header_hex();
                    let m = decoded.root;
                    let box_name = m.get("box").and_then(|v| v.as_str()).unwrap_or("");
                    if box_name != "Report" && box_name != "Archive" {
                        return None;
                    }
                    let btype = classify_mail(&m)?;
                    let mut rec = extract_motte_details(&m, &fname, catalog, Some(btype)).ok()?;
                    rec.raw_header = header_hex;
                    if ignore_non_main && !main_uids.is_empty() {
                        let clean_rec = rec.account_id.strip_prefix("player_").unwrap_or(&rec.account_id).trim();
                        let is_main = !clean_rec.is_empty() && main_uids.iter().any(|u| {
                            let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                            clean_u == clean_rec
                        });
                        if !is_main {
                            return Some(Err((fname.to_string(), rec.account_id)));
                        }
                    }
                    let backup_dst = vault_dir.join(&*fname);
                    if !backup_dst.exists() && fpath.starts_with(&mail_dir) {
                        let _ = std::fs::copy(fpath, &backup_dst);
                    }
                    Some(Ok(rec))
                })
                .collect();

            for item in chunk_items {
                match item {
                    Ok(rec) => scanned_records.push(rec),
                    Err(ign) => ignored_files.push(ign),
                }
            }
        }

        if !ignored_files.is_empty() {
            let v = self.vault.read().unwrap_or_else(|e| e.into_inner());
            v.mark_files_ignored(&ignored_files);
        }

        let new_added = if !scanned_records.is_empty() {
            self.invalidate_records_cache();
            let mut v = self.vault.write().unwrap_or_else(|e| e.into_inner());
            v.upsert_batch(scanned_records)
        } else {
            0
        };

        if new_added > 0 {
            self.notify_sync_trigger();
            let _ = self.ui_sender.send(WatcherUiEvent::BatchImported {
                new_count: new_added,
            });
        }

        let total_all = self.vault.read().unwrap_or_else(|e| e.into_inner()).total_count();

        let (mode_cnt, active_cnt) = self.recompute_filtered_records_and_stats();
        *self.is_scanning.write().unwrap_or_else(|e| e.into_inner()) = false;

        trim_memory_working_set();

        let sync_msg = match lang {
            AppLanguage::Vietnamese => format!(
                "Đồng bộ Vault hoàn tất: Tổng số {} thư trong kho lưu trữ (+{} thư mới). Đang lọc {} trận theo chế độ ({} trận khớp ngày).",
                total_all, new_added, mode_cnt, active_cnt
            ),
            AppLanguage::English => format!(
                "Vault synchronization complete: {} total mails in archive (+{} new). Filtering {} records by mode ({} matching date).",
                total_all, new_added, mode_cnt, active_cnt
            ),
        };
        self.log("SUCCESS", &sync_msg);

        if *self.is_watching.read().unwrap_or_else(|e| e.into_inner()) {
            if !self.is_observer_running() {
                self.start_observer();
            } else {
                let watch_msg = match lang {
                    AppLanguage::Vietnamese => format!("Đang theo dõi: {}", mail_dir.display()),
                    AppLanguage::English => format!("Watching: {}", mail_dir.display()),
                };
                self.set_status(WatcherStatus::Running(watch_msg));
            }
        } else {
            let stopped_msg = match lang {
                AppLanguage::Vietnamese => "Đã dừng theo dõi".to_string(),
                AppLanguage::English => "Watching stopped".to_string(),
            };
            self.set_status(WatcherStatus::Stopped(stopped_msg));
        }
    }

    pub(super) fn start_observer(&self) -> bool {
        if let Some(old_stop) = self.stop_signal.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = old_stop.send(());
        }

        let mail_dir = self.get_mail_dir();
        let lang = self.get_language();
        let (tx_notify, rx_notify) = channel();

        let mut watcher = match RecommendedWatcher::new(tx_notify, Config::default()) {
            Ok(w) => w,
            Err(e) => {
                let err_msg = match lang {
                    AppLanguage::Vietnamese => format!("Lỗi khởi tạo RecommendedWatcher: {}", e),
                    AppLanguage::English => format!("Error initializing RecommendedWatcher: {}", e),
                };
                self.log("ERROR", &err_msg);
                *self.stop_signal.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *self.is_watching.write().unwrap_or_else(|e| e.into_inner()) = false;
                self.set_status(WatcherStatus::Error(e.to_string()));
                return false;
            }
        };

        if let Err(e) = watcher.watch(&mail_dir, RecursiveMode::NonRecursive) {
            let err_msg = match lang {
                AppLanguage::Vietnamese => format!("Lỗi lắng nghe thư mục {}: {}", mail_dir.display(), e),
                AppLanguage::English => format!("Error watching directory {}: {}", mail_dir.display(), e),
            };
            self.log("ERROR", &err_msg);
            *self.stop_signal.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.is_watching.write().unwrap_or_else(|e| e.into_inner()) = false;
            self.set_status(WatcherStatus::Error(e.to_string()));
            return false;
        }

        let (tx_stop, rx_stop) = channel();
        *self.stop_signal.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx_stop);
        *self.is_watching.write().unwrap_or_else(|e| e.into_inner()) = true;

        let (status_text, log_text) = match lang {
            AppLanguage::Vietnamese => (
                format!("Đang theo dõi: {}", mail_dir.display()),
                format!("Bắt đầu lắng nghe thay đổi thời gian thực tại: {}", mail_dir.display()),
            ),
            AppLanguage::English => (
                format!("Watching: {}", mail_dir.display()),
                format!("Started real-time listening for changes at: {}", mail_dir.display()),
            ),
        };
        if !self.is_scanning() {
            self.set_status(WatcherStatus::Running(status_text));
        }
        self.log("INFO", &log_text);

        let self_clone = self.clone_handle();

        thread::spawn(move || {
            let _keep_watcher_alive = watcher;
            let mut recent_events: HashMap<PathBuf, Instant> = HashMap::new();

            loop {
                if matches!(rx_stop.try_recv(), Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected)) {
                    self_clone.flush_vault_if_dirty();
                    break;
                }

                self_clone.check_and_flush_vault_debounce(Duration::from_millis(1500));

                if let Ok(res) = rx_notify.recv_timeout(Duration::from_millis(100)) {
                    match res {
                        Ok(event) => {
                            if matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                                let is_create = matches!(event.kind, EventKind::Create(_));
                                for path in event.paths {
                                    let fname = path
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy();
                                    if !fname.starts_with("Persistent.Mail.") {
                                        continue;
                                    }

                                    let now = Instant::now();
                                    if recent_events.len() > 100 {
                                        recent_events.retain(|_, last_time| now.duration_since(*last_time) < Duration::from_secs(10));
                                    }

                                    let debounce_threshold = if is_create {
                                        Duration::from_millis(50)
                                    } else {
                                        Duration::from_millis(200)
                                    };

                                    if let Some(last_time) = recent_events.get(&path) {
                                        if now.duration_since(*last_time) < debounce_threshold {
                                            continue;
                                        }
                                    }
                                    recent_events.insert(path.clone(), now);

                                    let self_inner = self_clone.clone_handle();
                                    thread::spawn(move || {
                                        self_inner.process_file_async(&path);
                                    });
                                }
                            }
                        }
                        Err(e) => {
                            let warn_msg = match self_clone.get_language() {
                                AppLanguage::Vietnamese => format!("Lỗi watcher event: {}", e),
                                AppLanguage::English => format!("Watcher event error: {}", e),
                            };
                            self_clone.log("WARN", &warn_msg);
                        }
                    }
                }
            }
        });

        true
    }

    pub(super) fn process_file_async(&self, path: &Path) {
        let fname = path.file_name().unwrap_or_default().to_string_lossy().to_string();

        let mut file_buf = Vec::new();

        for attempt in 0..6 {
            if let Ok(b) = read_file_shared(path) {
                if b.len() >= 10 && b[0] == 0xFF && b[9] == 0x05 {
                    file_buf = b;
                    break;
                }
            }

            let vault_path = self.get_vault_binary_dir().join(&fname);
            if vault_path.is_file() {
                if let Ok(b) = read_file_shared(&vault_path) {
                    if b.len() >= 10 && b[0] == 0xFF && b[9] == 0x05 {
                        file_buf = b;
                        break;
                    }
                }
            }

            let sleep_ms = 15 * (1 << attempt);
            thread::sleep(Duration::from_millis(sleep_ms));
        }

        if file_buf.is_empty() {
            return;
        }

        let decoded = match decode_mail_bytes_with_header(&file_buf) {
            Ok(val) => val,
            Err(_) => return,
        };
        let header_hex = decoded.header_hex();
        let m = decoded.root;

        let box_name = m.get("box").and_then(|v| v.as_str()).unwrap_or("");
        if box_name != "Report" && box_name != "Archive" {
            return;
        }

        let btype = match classify_mail(&m) {
            Some(t) => t,
            None => return,
        };

        let mut rec = match extract_motte_details(&m, &fname, &self.catalog, Some(btype)) {
            Ok(r) => r,
            Err(_) => return,
        };
        rec.raw_header = header_hex;

        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();
        if ignore_non_main && !main_uids.is_empty() {
            let clean_rec = rec.account_id.strip_prefix("player_").unwrap_or(&rec.account_id).trim();
            let is_main = !clean_rec.is_empty() && main_uids.iter().any(|u| {
                let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                clean_u == clean_rec
            });
            if !is_main {
                let v = self.vault.read().unwrap_or_else(|e| e.into_inner());
                v.mark_files_ignored(&[(fname, rec.account_id)]);
                return;
            }
        }

        let _ = self.vault.read().unwrap_or_else(|e| e.into_inner()).backup_binary_bytes(&fname, &file_buf);

        let is_new = {
            let mut v = self.vault.write().unwrap_or_else(|e| e.into_inner());
            v.upsert(rec.clone())
        };

        if !is_new {
            return;
        }

        self.mark_vault_dirty();
        self.notify_sync_trigger();
        self.invalidate_records_cache();

        let loot_preview: Vec<String> = rec
            .item_totals
            .iter()
            .take(3)
            .map(|(k, v)| format!("{}: {}", k, crate::model::format_num(*v)))
            .collect();

        let preview_str = loot_preview.join(", ");
        let lang = self.get_language();
        let target_display = rec.display_target(lang);
        if btype == "gathering" {
            let msg = match lang {
                AppLanguage::Vietnamese => format!(
                    "Phát hiện thu thập mới: {} (Cấp {}) [Đã bảo vệ trong Vault] | Thu hoạch: {}",
                    target_display,
                    rec.target_level,
                    preview_str
                ),
                AppLanguage::English => format!(
                    "Detected new gathering: {} (Lvl {}) [Secured in Vault] | Harvest: {}",
                    target_display,
                    rec.target_level,
                    preview_str
                ),
            };
            self.log("SUCCESS", &msg);
        } else {
            let msg = match lang {
                AppLanguage::Vietnamese => format!(
                    "Phát hiện mới: {} ({}% ST, Tier {}) [Đã bảo vệ trong Vault] | Quà: {}",
                    target_display,
                    rec.damage_pct,
                    rec.plunder_tier,
                    preview_str
                ),
                AppLanguage::English => format!(
                    "Detected new battle: {} ({}% DMG, Tier {}) [Secured in Vault] | Loot: {}",
                    target_display,
                    rec.damage_pct,
                    rec.plunder_tier,
                    preview_str
                ),
            };
            self.log("SUCCESS", &msg);
        }

        let _ = self.ui_sender.send(WatcherUiEvent::MailDetected {
            target: rec.target.clone(),
            damage_pct: rec.damage_pct,
            tier: rec.plunder_tier,
            is_new: true,
            loot_summary: preview_str,
        });

        self.recompute_filtered_records_and_stats();
    }

    fn clone_handle(&self) -> Self {
        Self {
            mail_dir: Arc::clone(&self.mail_dir),
            out_dir: Arc::clone(&self.out_dir),
            mode: Arc::clone(&self.mode),
            language: Arc::clone(&self.language),
            start_date: Arc::clone(&self.start_date),
            end_date: Arc::clone(&self.end_date),
            days: Arc::clone(&self.days),
            selected_account: Arc::clone(&self.selected_account),
            main_account_uids: Arc::clone(&self.main_account_uids),
            ignore_non_main_reports: Arc::clone(&self.ignore_non_main_reports),
            active_records: Arc::clone(&self.active_records),
            cached_all_records: Arc::clone(&self.cached_all_records),
            stats: Arc::clone(&self.stats),
            catalog: Arc::clone(&self.catalog),
            vault: Arc::clone(&self.vault),
            vault_dirty: Arc::clone(&self.vault_dirty),
            has_unbacked_cloud_data: Arc::clone(&self.has_unbacked_cloud_data),
            last_vault_mutation: Arc::clone(&self.last_vault_mutation),
            is_watching: Arc::clone(&self.is_watching),
            is_scanning: Arc::clone(&self.is_scanning),
            ui_sender: self.ui_sender.clone(),
            stop_signal: Arc::clone(&self.stop_signal),
            sync_tx: Arc::clone(&self.sync_tx),
        }
    }
}
