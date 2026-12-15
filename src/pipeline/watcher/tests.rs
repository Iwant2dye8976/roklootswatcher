use std::thread;

use super::*;
use crate::classifier::classify_mail;

    use crate::lilith_stream::decode_mail_file;

    #[test]
    fn test_watcher_process_gathering_mail() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let mail = decode_mail_file(&path).expect("Decode mail");
        let btype = classify_mail(&mail);
        assert_eq!(btype, Some("gathering"));

        let rec = crate::classifier::extract_gathering_details(&mail, "Persistent.Mail.1002220217856803764")
            .expect("Extract gathering");
        assert_eq!(rec.battle_type, "gathering");
        assert_eq!(rec.target_level, "6");
        assert_eq!(rec.target, "Mỏ Đá Cấp 6");
    }

    #[test]
    fn test_watcher_cloud_unbacked_data_lifecycle() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_cloud_dirty_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(temp_dir.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        assert!(!watcher.has_unbacked_cloud_data());

        watcher.mark_vault_dirty();
        assert!(watcher.has_unbacked_cloud_data());

        watcher.set_cloud_clean();
        assert!(!watcher.has_unbacked_cloud_data());

        watcher.mark_cloud_dirty();
        assert!(watcher.has_unbacked_cloud_data());

        watcher.set_cloud_unbacked(false);
        assert!(!watcher.has_unbacked_cloud_data());

        watcher.set_cloud_unbacked(true);
        assert!(watcher.has_unbacked_cloud_data());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_stop_flushes_dirty_vault_when_paused() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_flush_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(temp_dir.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        assert!(!watcher.is_watching());

        watcher.mark_vault_dirty();
        assert!(watcher.vault_dirty.load(std::sync::atomic::Ordering::SeqCst));

        watcher.stop();
        assert!(!watcher.vault_dirty.load(std::sync::atomic::Ordering::SeqCst), "Dirty flag must be cleared by flush on stop");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_with_initial_scan_marks_watching_immediately() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_initial_scan_watch_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(temp_dir.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        assert!(!watcher.is_watching());
        assert!(!watcher.is_scanning());

        // Calling start(true) must transition is_watching to true immediately so
        // that initial UI state queries during scanning do not report PAUSED.
        watcher.start(true);
        assert!(watcher.is_watching());
        assert!(watcher.is_observer_running());

        watcher.stop();
        assert!(!watcher.is_watching());
        assert!(!watcher.is_observer_running());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_with_initial_scan_starts_observer_and_detects_live_mail() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_live_scan_init_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        assert!(!watcher.is_watching());
        assert!(!watcher.is_observer_running());

        // Calling start(true) must start the observer thread and mark watching true
        watcher.start(true);
        assert!(watcher.is_watching());
        assert!(watcher.is_observer_running());

        // Wait for initial scan to complete
        let start_wait = std::time::Instant::now();
        while watcher.is_scanning() && start_wait.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!watcher.is_scanning());
        assert!(watcher.is_watching());
        assert!(watcher.is_observer_running());

        // Write a real mail fixture into mailcache to simulate game creating a report
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture_path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let target_mail = mailcache.join("Persistent.Mail.1002220217856803764");
        std::fs::copy(&fixture_path, &target_mail).expect("Failed to copy fixture");

        // The background observer should detect the file and notify via UI channel
        let mut mail_detected = false;
        let event_timeout = std::time::Instant::now();
        while event_timeout.elapsed() < Duration::from_secs(5) {
            if let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(200)) {
                if let WatcherUiEvent::MailDetected { target, is_new, .. } = event {
                    assert_eq!(target, "Mỏ Đá Cấp 6");
                    assert!(is_new);
                    mail_detected = true;
                    break;
                }
            }
        }
        assert!(mail_detected, "Live mail must be detected by observer when start(true) is used");

        watcher.stop();
        assert!(!watcher.is_watching());
        assert!(!watcher.is_observer_running());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_without_initial_scan_starts_observer_and_detects_live_mail() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_live_scan_no_init_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        assert!(!watcher.is_watching());
        assert!(!watcher.is_observer_running());

        // Calling start(false) must start the observer thread without running initial scan
        watcher.start(false);
        assert!(watcher.is_watching());
        assert!(!watcher.is_scanning());
        assert!(watcher.is_observer_running());

        // Write a real mail fixture into mailcache to simulate game creating a report
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture_path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let target_mail = mailcache.join("Persistent.Mail.1002220217856803764");
        std::fs::copy(&fixture_path, &target_mail).expect("Failed to copy fixture");

        // The background observer should detect the file and notify via UI channel
        let mut mail_detected = false;
        let event_timeout = std::time::Instant::now();
        while event_timeout.elapsed() < Duration::from_secs(5) {
            if let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(200)) {
                if let WatcherUiEvent::MailDetected { target, is_new, .. } = event {
                    assert_eq!(target, "Mỏ Đá Cấp 6");
                    assert!(is_new);
                    mail_detected = true;
                    break;
                }
            }
        }
        assert!(mail_detected, "Live mail must be detected by observer when start(false) is used");

        watcher.stop();
        assert!(!watcher.is_watching());
        assert!(!watcher.is_observer_running());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_observer_stops_existing_observer_preventing_leak() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_obs_reenter_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, _rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        watcher.start_observer();
        assert!(watcher.is_observer_running());

        // Starting observer again while one is active should cleanly replace the old observer
        watcher.start_observer();
        assert!(watcher.is_observer_running());

        watcher.stop();
        assert!(!watcher.is_observer_running());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_observer_failure_resets_stop_signal_and_watching() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_obs_fail_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        // Delete the directory before starting observer to trigger watch error
        let _ = std::fs::remove_dir_all(&mailcache);

        watcher.start_observer();

        // Give the background thread time to fail watcher.watch()
        let start_wait = std::time::Instant::now();
        let mut got_error = false;
        while start_wait.elapsed() < Duration::from_secs(3) {
            if let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(50)) {
                if let WatcherUiEvent::StatusChanged(WatcherStatus::Error(_)) = event {
                    got_error = true;
                    break;
                }
            }
        }
        assert!(got_error, "Should emit WatcherStatus::Error when directory cannot be watched");
        assert!(!watcher.is_watching(), "is_watching must be reset to false on watcher setup failure");
        assert!(!watcher.is_observer_running(), "stop_signal must be reset to None on watcher setup failure");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_start_with_initial_scan_preserves_error_when_observer_fails() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_obs_err_scan_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        // Delete directory right before starting to test non-existent dir
        let _ = std::fs::remove_dir_all(&mailcache);

        // Calling start(true) should abort early if mailcache directory does not exist
        watcher.start(true);

        let mut got_stopped = false;
        let mut got_scanning = false;
        let start_wait = std::time::Instant::now();
        while start_wait.elapsed() < Duration::from_millis(500) {
            if let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(50)) {
                match event {
                    WatcherUiEvent::StatusChanged(WatcherStatus::Stopped(_)) => got_stopped = true,
                    WatcherUiEvent::StatusChanged(WatcherStatus::Scanning(_)) => got_scanning = true,
                    _ => {}
                }
            }
        }
        assert!(got_stopped, "Must emit WatcherStatus::Stopped when directory does not exist");
        assert!(!got_scanning, "Must not start scanning when directory does not exist");
        assert!(!watcher.is_watching());
        assert!(!watcher.is_scanning());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_rescan_when_paused_emits_stopped_status_and_clears_scanning() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_rescan_paused_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        assert!(!watcher.is_watching());
        assert!(!watcher.is_scanning());

        // Trigger rescan while watching is paused
        watcher.rescan();

        // Wait for scanning to start and then finish
        let start_wait = std::time::Instant::now();
        let mut got_scanning = false;
        let mut got_stopped = false;
        while start_wait.elapsed() < Duration::from_secs(3) {
            if let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(50)) {
                match event {
                    WatcherUiEvent::StatusChanged(WatcherStatus::Scanning(_)) => {
                        got_scanning = true;
                    }
                    WatcherUiEvent::StatusChanged(WatcherStatus::Stopped(_)) => {
                        got_stopped = true;
                        if !watcher.is_scanning() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }

        assert!(got_scanning, "Rescan while paused must emit WatcherStatus::Scanning");
        assert!(got_stopped, "Rescan while paused must emit WatcherStatus::Stopped on completion");
        assert!(!watcher.is_scanning(), "is_scanning must be false after rescan finishes");
        assert!(!watcher.is_watching(), "is_watching must remain false");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_process_file_duplicate_is_ignored() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_proc_dup_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture_path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let target_mail = mailcache.join("Persistent.Mail.1002220217856803764");
        std::fs::copy(&fixture_path, &target_mail).expect("Failed to copy fixture");

        // First ingestion: must detect new mail
        watcher.process_file_async(&target_mail);
        let mut detected_first = false;
        while let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(100)) {
            if let WatcherUiEvent::MailDetected { target, is_new, .. } = event {
                assert_eq!(target, "Mỏ Đá Cấp 6");
                assert!(is_new);
                detected_first = true;
                break;
            }
        }
        assert!(detected_first, "First call must detect mail");

        // Drain any remaining events in rx_ui
        while rx_ui.try_recv().is_ok() {}

        // Second ingestion of same file: must be a no-op (duplicate ignored)
        watcher.process_file_async(&target_mail);
        let mut detected_second = false;
        while let Ok(event) = rx_ui.recv_timeout(Duration::from_millis(100)) {
            if let WatcherUiEvent::MailDetected { .. } = event {
                detected_second = true;
                break;
            }
        }
        assert!(!detected_second, "Duplicate mail file must be ignored and not re-emit MailDetected");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_dirty_retained_on_error() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_dirty_err_{}_{}", std::process::id(), unique));
        let _ = std::fs::create_dir_all(&temp_dir);

        let vault_file = temp_dir.join("rok_history_vault.json");
        std::fs::write(&vault_file, b"{ corrupted_json").unwrap();

        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(temp_dir.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        watcher.mark_vault_dirty();
        assert!(watcher.vault_dirty.load(std::sync::atomic::Ordering::SeqCst));

        watcher.flush_vault_if_dirty();
        assert!(
            watcher.vault_dirty.load(std::sync::atomic::Ordering::SeqCst),
            "Dirty flag must be retained (set back to true) when save_to_disk fails"
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_watcher_date_range_label_bilingual() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_date_label_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            None,
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        watcher.set_language(AppLanguage::Vietnamese);
        assert_eq!(watcher.get_date_range_label(), "Tất cả thời gian");
        watcher.set_language(AppLanguage::English);
        assert_eq!(watcher.get_date_range_label(), "All time");

        watcher.set_date_filter(None, None, Some(7));
        watcher.set_language(AppLanguage::Vietnamese);
        assert_eq!(watcher.get_date_range_label(), "7 ngày gần nhất");
        watcher.set_language(AppLanguage::English);
        assert_eq!(watcher.get_date_range_label(), "Last 7 days");

        let d1 = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 10, 10).unwrap();
        watcher.set_date_filter(Some(d1), Some(d2), None);
        watcher.set_language(AppLanguage::Vietnamese);
        assert_eq!(watcher.get_date_range_label(), "Từ 2026-10-01 đến 2026-10-10");
        watcher.set_language(AppLanguage::English);
        assert_eq!(watcher.get_date_range_label(), "From 2026-10-01 to 2026-10-10");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_process_file_skips_non_report_backup() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_skip_backup_{}", std::process::id()));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        let mut valid = vec![0; 10];
        valid[0] = 0xFF;
        valid[9] = 0x05;
        valid.push(0xFF);

        let mail_path = mailcache.join("Persistent.Mail.888888");
        std::fs::write(&mail_path, &valid).unwrap();

        watcher.process_file_async(&mail_path);

        let vault_file = watcher.get_vault_binary_dir().join("Persistent.Mail.888888");
        assert!(!vault_file.exists(), "Non-report mail must NOT be backed up to mail_vault");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_scan_for_mailcache_env_var_valid_and_invalid() {
        let temp = std::env::temp_dir().join("rok_test_mailcache_valid");
        let _ = std::fs::create_dir_all(&temp);

        std::env::set_var("ROK_MAIL_DIR", &temp);
        assert_eq!(scan_for_mailcache(), Some(temp.clone()));

        std::env::set_var("ROK_MAIL_DIR", "Z:\\non_existent_folder_path_xyz_123");
        let res = scan_for_mailcache();
        assert_ne!(res, Some(PathBuf::from("Z:\\non_existent_folder_path_xyz_123")));

        std::env::remove_var("ROK_MAIL_DIR");
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_probe_drive_path_validates_is_dir() {
        let temp_file = std::env::temp_dir().join("rok_test_not_a_dir.tmp");
        let _ = std::fs::write(&temp_file, b"not a dir");
        assert!(!probe_candidate_is_mailcache(&temp_file));
        let _ = std::fs::remove_file(&temp_file);
    }

    #[test]
    fn test_probe_candidate_is_mailcache_success_and_failures() {
        let base = std::env::temp_dir().join(format!("rok_test_probe_{}", std::process::id()));
        let valid_mc = base.join("save").join("mailcache");
        let invalid_parent = base.join("other").join("mailcache");
        let invalid_child = base.join("save").join("other");

        let _ = std::fs::create_dir_all(&valid_mc);
        let _ = std::fs::create_dir_all(&invalid_parent);
        let _ = std::fs::create_dir_all(&invalid_child);

        assert!(probe_candidate_is_mailcache(&valid_mc));
        assert!(!probe_candidate_is_mailcache(&invalid_parent));
        assert!(!probe_candidate_is_mailcache(&invalid_child));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_probe_directory_tree_finds_nested_candidate() {
        let base = std::env::temp_dir().join(format!("rok_test_tree_{}", std::process::id()));
        let nested_mc = base
            .join("CustomGames")
            .join("Rise of Kingdoms")
            .join("Rise of Kingdoms Game")
            .join("save")
            .join("mailcache");
        let _ = std::fs::create_dir_all(&nested_mc);

        let found = probe_directory_tree(&base, 2);
        assert_eq!(found, Some(nested_mc));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_detect_default_mail_dir_fallback() {
        std::env::remove_var("ROK_MAIL_DIR");
        let p = detect_default_mail_dir();
        assert!(!p.as_os_str().is_empty());
    }

    #[test]
    fn test_watcher_export_and_import_vault_json() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_watcher_json_{}_{}", std::process::id(), unique));
        let _ = std::fs::create_dir_all(&temp_dir);

        let (tx, _rx) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(temp_dir.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        assert_eq!(watcher.get_vault_total_count(), 0);

        // Test export empty vault
        let export_res = watcher.export_vault_json();
        assert!(export_res.is_ok());
        let json_str = export_res.unwrap();
        assert!(json_str.contains("\"records\": []") || json_str.contains("\"records\":[]"));

        // Test import valid JSON with records
        let sample_json = r#"{
            "version": 1,
            "last_updated": "2026-11-01 12:00:00",
            "total_records": 1,
            "records": [
                {
                    "filename": "mail_001.bin",
                    "mail_id": "999901",
                    "battle_type": "barbarian",
                    "time_raw": 1700000000,
                    "time_utc": "2026-11-01 12:00:00",
                    "time_vn": "2026-11-01 19:00:00",
                    "target": "Barbarian Fort 5",
                    "target_level": "5",
                    "talent_add": 0,
                    "pos_x": 100,
                    "pos_y": 200,
                    "damage_pct": 100,
                    "plunder_tier": 0,
                    "items": [],
                    "item_totals": {},
                    "content": ""
                }
            ]
        }"#;

        let import_res = watcher.import_vault_json(sample_json);
        assert_eq!(import_res.unwrap(), 1);
        assert_eq!(watcher.get_vault_total_count(), 1);

        // Test export non-empty vault
        let exported_after = watcher.export_vault_json().unwrap();
        assert!(exported_after.contains("999901"));

        // Test import invalid JSON returns Err
        let bad_import = watcher.import_vault_json("{ not valid json");
        assert!(bad_import.is_err());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_watcher_triggers_sync_on_new_record() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_trig_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, _rx_ui) = std::sync::mpsc::channel();
        let watcher = RoKMailWatcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        let (sync_tx, sync_rx) = std::sync::mpsc::channel();
        watcher.set_sync_channel(sync_tx);

        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture_path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let mail_path = mailcache.join("Persistent.Mail.1002220217856803764");
        std::fs::copy(&fixture_path, &mail_path).expect("Failed to copy fixture");

        // First process: new record added -> should send TriggerDelta
        watcher.process_mail_file(&mail_path);

        let cmd = sync_rx.recv_timeout(std::time::Duration::from_millis(500));
        assert!(cmd.is_ok(), "Expected TriggerDelta to be received on new record");
        match cmd.unwrap() {
            crate::cloud_sync::SyncCommand::TriggerDelta => {}
            other => panic!("Expected TriggerDelta, got {:?}", other),
        }

        // Second process: duplicate record -> should NOT send TriggerDelta
        watcher.process_mail_file(&mail_path);
        let second_cmd = sync_rx.try_recv();
        assert!(second_cmd.is_err(), "Duplicate record should not trigger delta sync");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_watcher_sync_channel_resilience_none_and_disconnected() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_res_{}_{}", std::process::id(), unique));
        let mailcache = temp_dir.join("mailcache");
        let _ = std::fs::create_dir_all(&mailcache);

        let (tx_ui, _rx_ui) = std::sync::mpsc::channel();
        let watcher = Watcher::new(
            Some(mailcache.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx_ui,
        );

        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fixture_path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let mail_path = mailcache.join("Persistent.Mail.1002220217856803764");
        std::fs::copy(&fixture_path, &mail_path).expect("Failed to copy fixture");

        // 1. Without sync channel set: should process safely without error
        watcher.process_mail_file(&mail_path);
        assert_eq!(watcher.get_vault_total_count(), 1);

        // 2. With disconnected sync channel (receiver dropped): should not panic
        let (sync_tx, sync_rx) = std::sync::mpsc::channel();
        drop(sync_rx);
        watcher.set_sync_channel(sync_tx);
        // Force notify:
        watcher.notify_sync_trigger();

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_account_filtering_and_separation() {
        use std::sync::mpsc::channel;
        let temp_dir = std::env::temp_dir().join(format!("rok_test_acc_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let (tx, _rx) = channel();
        let watcher = RoKMailWatcher::new(
            Some(temp_dir.clone()),
            Some(temp_dir.clone()),
            FilterMode::AllTargets,
            LootCatalog::empty(),
            tx,
        );

        let rec_a = BattleRecord {
            mail_id: "m_a".into(),
            account_id: "11111".into(),
            player_name: "GovernorA".into(),
            battle_type: "fort".into(),
            ..Default::default()
        };
        let rec_b = BattleRecord {
            mail_id: "m_b".into(),
            account_id: "22222".into(),
            player_name: "GovernorB".into(),
            battle_type: "fort".into(),
            ..Default::default()
        };

        {
            let mut v = watcher.vault.write().unwrap();
            v.upsert(rec_a);
            v.upsert(rec_b);
        }

        // Initially no account filter -> 2 active records
        watcher.recompute_filtered_records_and_stats();
        assert_eq!(watcher.get_active_count(), 2);

        let accounts = watcher.get_accounts();
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0], ("11111".to_string(), "GovernorA (11111)".to_string()));
        assert_eq!(accounts[1], ("22222".to_string(), "GovernorB (22222)".to_string()));

        // Filter for Account A only
        watcher.set_account_filter(Some("11111".to_string()));
        assert_eq!(watcher.get_active_count(), 1);
        assert_eq!(watcher.get_active_records()[0].account_id, "11111");

        // Filter for Account B only
        watcher.set_account_filter(Some("22222".to_string()));
        assert_eq!(watcher.get_active_count(), 1);
        assert_eq!(watcher.get_active_records()[0].account_id, "22222");

        // Clear account filter -> back to 2
        watcher.set_account_filter(None);
        assert_eq!(watcher.get_active_count(), 2);

        // When main_account_uids configured and ignore_non_main_reports enabled
        watcher.set_main_account_uids(vec!["11111".to_string()]);
        watcher.set_ignore_non_main_reports(true);
        assert_eq!(watcher.count_non_main_records(), 0);
        let detected = watcher.get_all_detected_accounts();
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].0, "11111");

        // When ignore_non_main_reports disabled
        watcher.set_ignore_non_main_reports(false);
        assert_eq!(watcher.count_non_main_records(), 1);
        let detected_all = watcher.get_all_detected_accounts();
        assert_eq!(detected_all.len(), 2);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

