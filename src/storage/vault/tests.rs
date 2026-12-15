use std::collections::HashMap;

use super::*;


    #[test]
    fn test_vault_sqlite_init_creates_db() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sqlite_init_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        let vault = MailVault::new(&temp_dir);
        assert_eq!(vault.total_count(), 0);
        assert!(temp_dir.join("rok_history_vault.db").exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sqlite_wal_mode() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_wal_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        let vault = MailVault::new(&temp_dir);
        let conn = vault.conn();
        let journal_mode: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0)).unwrap();
        assert_eq!(journal_mode.to_lowercase(), "wal");

        let sync_mode: i64 = conn.query_row("PRAGMA synchronous;", [], |r| r.get(0)).unwrap();
        // 1 = NORMAL
        assert_eq!(sync_mode, 1);

        drop(conn);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_record_dedup_key() {
        let rec1 = BattleRecord {
            filename: "Persistent.Mail.123".into(),
            mail_id: "123".into(),
            battle_type: "motte".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Motte".into(),
            target_level: "10".into(),
            talent_add: 0,
            pos_x: 100,
            pos_y: 200,
            damage_pct: 50,
            plunder_tier: 6,
            items: vec![],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        assert_eq!(get_record_dedup_key(&rec1), "id:123");

        let mut rec2 = rec1.clone();
        rec2.mail_id = "".into();
        assert_eq!(get_record_dedup_key(&rec2), "file:Persistent.Mail.123");

        let mut rec3 = rec2.clone();
        rec3.filename = "".into();
        assert_eq!(get_record_dedup_key(&rec3), "sig:1000:motte:100:200:50");
    }

    #[test]
    fn test_vault_upsert_and_dedup() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_vault_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let mut vault = MailVault::new(&temp_dir);
        assert_eq!(vault.total_count(), 0);

        let rec = BattleRecord {
            filename: "Persistent.Mail.999".into(),
            mail_id: "999".into(),
            battle_type: "fort".into(),
            time_raw: 5000,
            time_utc: "".into(),
            time_vn: "2026-10-22 10:00:00".into(),
            target: "Barbarian Fort 10".into(),
            target_level: "10".into(),
            talent_add: 0,
            pos_x: 500,
            pos_y: 600,
            damage_pct: 45,
            plunder_tier: 6,
            items: vec![],
            item_totals: HashMap::new(),
            content: "Test".into(),
            ..Default::default()
        };

        assert!(vault.upsert(rec.clone()));
        assert_eq!(vault.total_count(), 1);

        assert!(!vault.upsert(rec));
        assert_eq!(vault.total_count(), 1);

        assert!(vault.save_to_disk().is_ok());

        let reloaded = MailVault::new(&temp_dir);
        assert_eq!(reloaded.total_count(), 1);
        assert_eq!(reloaded.get_records()[0].mail_id, "999");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_inspect_new_files() {
        if !Path::new("rok_history_vault.db").exists() && !Path::new("rok_history_vault.json").exists() {
            return;
        }
        let vault = MailVault::new(Path::new("."));
        if vault.total_count() < 609 {
            return;
        }
        let mut btypes = HashMap::new();
        for r in vault.get_records() {
            *btypes.entry(r.battle_type.clone()).or_insert(0) += 1;
            if r.battle_type == "barbarian" {
                assert!(!r.target_level.contains("60"), "Barbarian level must not contain 60: {:?}", r.target_level);
                assert!(!r.target.contains("60"), "Barbarian target must not contain 60: {:?}", r.target);
            }
        }
        if vault.total_count() == 609 {
            assert!(*btypes.get("motte").unwrap_or(&0) >= 14, "Phải nạp từ 14 chiến báo Motte trở lên");
            assert!(*btypes.get("fort").unwrap_or(&0) >= 19, "Phải nạp từ 19 chiến báo Fort trở lên");
            assert!(*btypes.get("barbarian").unwrap_or(&0) >= 476, "Phải nạp từ 476 chiến báo Barbarian trở lên");
            assert_eq!(*btypes.get("other").unwrap_or(&0), 0, "Không được có chiến báo nào bị phân loại nhầm thành other");
        }

        let motte_file = Path::new("motte_filtered_mails.json");
        if motte_file.exists() {
            if let Ok(data) = fs::read_to_string(motte_file) {
                let clean_data = data.trim_start_matches('\u{feff}');
                match serde_json::from_str::<serde_json::Value>(clean_data) {
                    Ok(mut json_val) => {
                        let mut modified = false;
                        if let Some(battles) = json_val.get_mut("battles").and_then(|b| b.as_array_mut()) {
                            for b in battles {
                                if b.get("battle_type").and_then(|v| v.as_str()) == Some("barbarian") {
                                    let mut needs_clean = false;
                                    let lvl = b.get("target_level").or_else(|| b.get("motte_level")).and_then(|v| v.as_str()).unwrap_or("");
                                    let tgt = b.get("target").and_then(|v| v.as_str()).unwrap_or("");
                                    if lvl.contains("60") || tgt.contains("60") {
                                        needs_clean = true;
                                    }
                                    if needs_clean {
                                        let min_lvl = if let Some((m, _)) = lvl.split_once("-60") {
                                            m.to_string()
                                        } else if let Some(pos) = tgt.find("-60") {
                                            tgt[..pos].split(|c: char| !c.is_numeric()).rfind(|s| !s.is_empty()).unwrap_or("").to_string()
                                        } else {
                                            "".to_string()
                                        };

                                        if !min_lvl.is_empty() {
                                            b["target_level"] = serde_json::Value::String(min_lvl.clone());
                                            let new_tgt = format!("Dã Man Cấp {}", min_lvl);
                                            b["target"] = serde_json::Value::String(new_tgt.clone());
                                            let px = b.get("pos_x").and_then(|v| v.as_i64()).unwrap_or(0);
                                            let py = b.get("pos_y").and_then(|v| v.as_i64()).unwrap_or(0);
                                            if px > 0 && py > 0 {
                                                b["content"] = serde_json::Value::String(format!("{} tại X:{} Y:{}", new_tgt, px, py));
                                            } else {
                                                b["content"] = serde_json::Value::String(new_tgt);
                                            }
                                            modified = true;
                                        }
                                    }
                                }
                            }
                        }
                        if modified {
                            assert!(serde_json::to_string_pretty(&json_val).is_ok());
                        }
                    }
                    Err(e) => {
                        eprintln!("Failed to parse motte_filtered_mails.json: {}", e);
                    }
                }
            }
        }
    }

    #[test]
    fn test_backup_and_survive_game_delete() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_survive_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let game_mailcache = temp_dir.join("game_mailcache");
        let _ = fs::create_dir_all(&game_mailcache);

        let vault = MailVault::new(&temp_dir);

        let sample_mail = game_mailcache.join("Persistent.Mail.999111");
        let sample_content = vec![0xFF, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x05, 0xFF];
        fs::write(&sample_mail, &sample_content).unwrap();

        let backup_result = vault.backup_binary_mail(&sample_mail);
        assert!(backup_result.is_ok());
        let backup_path = backup_result.unwrap();
        assert!(backup_path.exists());

        fs::remove_file(&sample_mail).unwrap();
        assert!(!sample_mail.exists());

        assert!(backup_path.exists());
        let saved_bytes = fs::read(&backup_path).unwrap();
        assert_eq!(saved_bytes, sample_content);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_corrupted_vault_file_backup_and_refusal() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_corrupt_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let vault_file = temp_dir.join("rok_history_vault.json");
        let corrupt_content = b"{\"version\": 1, \"records\": [corrupted raw bytes ...";
        fs::write(&vault_file, corrupt_content).unwrap();

        let vault = MailVault::new(&temp_dir);
        assert!(vault.is_corrupted(), "Vault must detect corrupted JSON file");

        let corrupt_backup = temp_dir.join("rok_history_vault.corrupt");
        assert!(corrupt_backup.exists(), "Must create .corrupt backup file");
        assert_eq!(fs::read(&corrupt_backup).unwrap(), corrupt_content);

        let save_res = vault.save_to_disk();
        assert!(save_res.is_err(), "Must refuse to overwrite corrupted vault");
        assert_eq!(fs::read(&vault_file).unwrap(), corrupt_content, "Original vault file must not be overwritten");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_contains_file_or_id_matching() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_contains_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let mut vault = MailVault::new(&temp_dir);

        let rec1 = BattleRecord {
            filename: "Persistent.Mail.1002220217856803764".into(),
            mail_id: "1002220217856803764".into(),
            battle_type: "barbarian".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "".into(),
            target_level: "".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 0,
            plunder_tier: 0,
            items: vec![],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };
        vault.upsert(rec1);

        assert!(vault.contains_file_or_id("Persistent.Mail.1002220217856803764"));
        assert!(vault.contains_file_or_id("1002220217856803764"));
        assert!(!vault.contains_file_or_id("Persistent.Mail.nonexistent"));

        let rec2 = BattleRecord {
            filename: "backup_file.mail".into(),
            mail_id: "".into(),
            battle_type: "fort".into(),
            time_raw: 2000,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "".into(),
            target_level: "".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 0,
            plunder_tier: 0,
            items: vec![],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };
        vault.upsert(rec2);

        assert!(vault.contains_file_or_id("backup_file.mail"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_query_latest_filtered() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_query_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);
        for i in 1..=10 {
            vault.upsert(BattleRecord {
                filename: format!("mail_{}", i),
                mail_id: i.to_string(),
                battle_type: if i % 2 == 0 { "fort".into() } else { "motte".into() },
                time_raw: i * 100,
                time_utc: "".into(),
                time_vn: "".into(),
                target: format!("Target {}", i),
                target_level: "1".into(),
                talent_add: 0,
                pos_x: 0,
                pos_y: 0,
                damage_pct: 100,
                plunder_tier: 0,
                items: vec![],
                item_totals: HashMap::new(),
                content: "".into(),
                ..Default::default()
            });
        }

        let forts = vault.query_latest_filtered(FilterMode::Fort, 3);
        assert_eq!(forts.len(), 3);
        assert_eq!(forts[0].time_raw, 1000);
        assert_eq!(forts[1].time_raw, 800);
        assert_eq!(forts[2].time_raw, 600);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_clean_binary_vault() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_clean_vault_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let vault = MailVault::new(&temp_dir);
        let bin_dir = vault.get_binary_dir();

        fs::write(bin_dir.join("file1.bin"), b"12345").unwrap();
        fs::write(bin_dir.join("file2.bin"), b"67890").unwrap();
        fs::write(bin_dir.join("file3.bin"), b"abc").unwrap();

        let (count, bytes) = vault.clean_binary_vault().expect("clean binary vault");
        assert_eq!(count, 3);
        assert_eq!(bytes, 13);
        assert!(!bin_dir.join("file1.bin").exists());
        assert!(!bin_dir.join("file2.bin").exists());
        assert!(!bin_dir.join("file3.bin").exists());

        let (count2, bytes2) = vault.clean_binary_vault().expect("clean empty vault");
        assert_eq!(count2, 0);
        assert_eq!(bytes2, 0);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_export_and_import_vault_json() {
        let temp1 = std::env::temp_dir().join(format!("rok_test_export_json_1_{}", std::process::id()));
        let temp2 = std::env::temp_dir().join(format!("rok_test_export_json_2_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp1);
        let _ = fs::remove_dir_all(&temp2);
        let _ = fs::create_dir_all(&temp1);
        let _ = fs::create_dir_all(&temp2);

        let mut v1 = MailVault::new(&temp1);
        let rec = BattleRecord {
            filename: "Persistent.Mail.555".into(),
            mail_id: "555".into(),
            battle_type: "fort".into(),
            time_raw: 9999,
            time_utc: "".into(),
            time_vn: "2026-11-01 10:00:00".into(),
            target: "Fort 5".into(),
            target_level: "5".into(),
            talent_add: 0,
            pos_x: 10,
            pos_y: 20,
            damage_pct: 100,
            plunder_tier: 5,
            items: vec![],
            item_totals: HashMap::new(),
            content: "Export test".into(),
            ..Default::default()
        };
        v1.upsert(rec);

        let json_str = v1.export_vault_json().expect("Export json failed");
        assert!(json_str.contains("\"total_records\": 1"));
        assert!(json_str.contains("\"mail_id\": \"555\""));

        let mut v2 = MailVault::new(&temp2);
        let imported = v2.import_records_from_json(&json_str).expect("Import json failed");
        assert_eq!(imported, 1);
        assert_eq!(v2.total_count(), 1);

        let r = &v2.get_records()[0];
        assert_eq!(r.mail_id, "555");
        assert_eq!(r.target, "Fort 5");

        let _ = fs::remove_dir_all(&temp1);
        let _ = fs::remove_dir_all(&temp2);
    }

    #[test]
    fn test_migration_from_json_to_db() {
        let temp = std::env::temp_dir().join(format!("rok_test_auto_mig_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let _ = fs::create_dir_all(&temp);

        let json_path = temp.join("rok_history_vault.json");
        let initial_json = serde_json::json!({
            "version": 1,
            "last_updated": "2026-10-29 12:00:00",
            "total_records": 1,
            "records": [{
                "filename": "Persistent.Mail.888",
                "mail_id": "888",
                "battle_type": "motte",
                "time_raw": 1234,
                "time_utc": "",
                "time_vn": "2026-10-29 12:00:00",
                "target": "Motte 15",
                "target_level": "15",
                "pos_x": 100,
                "pos_y": 200,
                "damage_pct": 50,
                "plunder_tier": 6,
                "items": [],
                "content": "Migrate Test"
            }]
        });
        fs::write(&json_path, serde_json::to_string_pretty(&initial_json).unwrap()).unwrap();

        let vault = MailVault::new(&temp);
        assert_eq!(vault.total_count(), 1);
        assert!(temp.join("rok_history_vault.db").exists());
        assert!(temp.join("rok_history_vault.json.migrated").exists());
        assert!(!json_path.exists());

        let rec = &vault.get_records()[0];
        assert_eq!(rec.mail_id, "888");
        assert_eq!(rec.target, "Motte 15");

        let _ = fs::remove_dir_all(&temp);
    }

    #[test]
    fn test_sanitize_records_sql() {
        let temp = std::env::temp_dir().join(format!("rok_test_sanitize_sql_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        let _ = fs::create_dir_all(&temp);

        let mut vault = MailVault::new(&temp);

        // 1. Pass record to be deleted
        vault.upsert(BattleRecord {
            filename: "mail_pass".into(),
            mail_id: "57774831178214367624".into(),
            battle_type: "barbarian".into(),
            time_raw: 100,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Pass 1".into(),
            target_level: "1".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![],
            item_totals: HashMap::new(),
            content: "Pass".into(),
            ..Default::default()
        });

        // 2. Barbarian level 60 with empty items to be deleted
        vault.upsert(BattleRecord {
            filename: "mail_lvl60_empty".into(),
            mail_id: "60601".into(),
            battle_type: "barbarian".into(),
            time_raw: 200,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Dã Man Cấp 60".into(),
            target_level: "60".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![],
            item_totals: HashMap::new(),
            content: "Dã Man Cấp 60".into(),
            ..Default::default()
        });

        // 3. Barbarian level 50-60 with items to be updated to level 50
        vault.upsert(BattleRecord {
            filename: "mail_lvl50_60".into(),
            mail_id: "60602".into(),
            battle_type: "barbarian".into(),
            time_raw: 300,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Dã Man Cấp 50-60 (x2)".into(),
            target_level: "50-60".into(),
            talent_add: 0,
            pos_x: 10,
            pos_y: 20,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![crate::model::ItemDrop {
                itype: 1,
                sub_type: 1,
                value: 10,
                pic: "".into(),
                name_vi: "Item".into(),
                name_en: "Item".into(),
                category: "Loot".into(),
                sprites: vec![],
            }],
            item_totals: HashMap::new(),
            content: "Dã Man Cấp 50-60 (x2)".into(),
            ..Default::default()
        });

        assert_eq!(vault.total_count(), 3);
        let removed = vault.sanitize_records();
        assert_eq!(removed, 2);
        assert_eq!(vault.total_count(), 1);

        let remaining = &vault.get_records()[0];
        assert_eq!(remaining.mail_id, "60602");
        assert_eq!(remaining.target_level, "50");
        assert_eq!(remaining.target, "Dã Man Cấp 50");
        assert_eq!(remaining.content, "Dã Man Cấp 50 tại X:10 Y:20");

        let _ = fs::remove_dir_all(&temp);
    }

    fn create_test_record(mail_id: &str, time_raw: i64) -> BattleRecord {
        BattleRecord {
            filename: format!("Persistent.Mail.{}", mail_id),
            mail_id: mail_id.to_string(),
            battle_type: "fort".to_string(),
            time_raw,
            time_utc: "".to_string(),
            time_vn: "".to_string(),
            target: "Target".to_string(),
            target_level: "1".to_string(),
            talent_add: 0,
            pos_x: 100,
            pos_y: 200,
            damage_pct: 50,
            plunder_tier: 1,
            items: vec![],
            item_totals: HashMap::new(),
            content: "Test content".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn test_vault_unsynced_and_mark_synced() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_unsynced_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);
        let rec = create_test_record("mail_001", 1000);
        assert!(vault.upsert(rec));

        let unsynced = vault.get_unsynced_records(10).unwrap();
        assert_eq!(unsynced.len(), 1);
        assert_eq!(unsynced[0].0, "id:mail_001");

        let marked = vault.mark_records_synced(&["id:mail_001".to_string()], 1700000000).unwrap();
        assert_eq!(marked, 1);

        let unsynced_after = vault.get_unsynced_records(10).unwrap();
        assert_eq!(unsynced_after.len(), 0);

        let (total, unsynced_cnt) = vault.get_sync_counts().unwrap();
        assert_eq!(total, 1);
        assert_eq!(unsynced_cnt, 0);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_cloud_user_id() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_cloud_user_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let vault = MailVault::new(&temp_dir);

        assert_eq!(vault.get_cloud_user_id().unwrap(), None);

        vault.set_cloud_user_id("user_abc123").unwrap();
        assert_eq!(vault.get_cloud_user_id().unwrap(), Some("user_abc123".to_string()));

        vault.set_cloud_user_id("user_xyz789").unwrap();
        assert_eq!(vault.get_cloud_user_id().unwrap(), Some("user_xyz789".to_string()));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_sync_queries_ordering_and_edge_cases() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_edge_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);

        // Empty vault sync counts
        let (total, unsynced) = vault.get_sync_counts().unwrap();
        assert_eq!(total, 0);
        assert_eq!(unsynced, 0);

        // Mark empty slice
        assert_eq!(vault.mark_records_synced(&[], 123456).unwrap(), 0);
        // Mark non-existent
        assert_eq!(vault.mark_records_synced(&["non_existent".to_string()], 123456).unwrap(), 0);

        // Insert records in non-chronological order
        vault.upsert(create_test_record("rec_3000", 3000));
        vault.upsert(create_test_record("rec_1000", 1000));
        vault.upsert(create_test_record("rec_2000", 2000));

        let (total, unsynced) = vault.get_sync_counts().unwrap();
        assert_eq!(total, 3);
        assert_eq!(unsynced, 3);

        // Limit 2 with ordering check (should be rec_1000, rec_2000)
        let page = vault.get_unsynced_records(2).unwrap();
        assert_eq!(page.len(), 2);
        assert_eq!(page[0].0, "id:rec_1000");
        assert_eq!(page[0].1.time_raw, 1000);
        assert_eq!(page[1].0, "id:rec_2000");
        assert_eq!(page[1].1.time_raw, 2000);

        // Mark rec_1000 as synced
        let updated = vault.mark_records_synced(&["id:rec_1000".to_string()], 1700000000).unwrap();
        assert_eq!(updated, 1);

        let (total, unsynced) = vault.get_sync_counts().unwrap();
        assert_eq!(total, 3);
        assert_eq!(unsynced, 2);

        // Remaining unsynced records
        let page2 = vault.get_unsynced_records(10).unwrap();
        assert_eq!(page2.len(), 2);
        assert_eq!(page2[0].0, "id:rec_2000");
        assert_eq!(page2[1].0, "id:rec_3000");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_restore_records_batch() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_vault_restore_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);

        // Pre-insert an unsynced record
        vault.upsert(create_test_record("pre_exist", 500));
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 1);

        let mut rec1 = create_test_record("pre_exist", 500); // conflict with existing unsynced
        rec1.account_id = "11111".into();
        rec1.player_name = "PlayerOne".into();
        let mut rec2 = create_test_record("new_restored", 600);
        rec2.account_id = "22222".into();
        rec2.player_name = "PlayerTwo".into();
        let restored = vault.restore_records_batch(&[rec1, rec2], Some(1700000000)).unwrap();
        assert_eq!(restored, 2);

        // Check account_id and player_name are preserved on restore
        let recs = vault.get_records();
        let r_new = recs.iter().find(|r| r.mail_id == "new_restored").unwrap();
        assert_eq!(r_new.account_id, "22222");
        assert_eq!(r_new.player_name, "PlayerTwo");

        // All should now have synced_at set, so unsynced is 0
        let (total, unsynced) = vault.get_sync_counts().unwrap();
        assert_eq!(total, 2);
        assert_eq!(unsynced, 0);

        // Test restoring with None (legacy fallback) leaves record unsynced
        let rec3 = create_test_record("legacy_restored", 700);
        let restored_legacy = vault.restore_records_batch(&[rec3], None).unwrap();
        assert_eq!(restored_legacy, 1);
        let (total2, unsynced2) = vault.get_sync_counts().unwrap();
        assert_eq!(total2, 3);
        assert_eq!(unsynced2, 1);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_mark_records_synced_with_nonexistent_key_returns_zero() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_vault_zero_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let vault = MailVault::new(&temp_dir);

        let marked = vault.mark_records_synced(&["non_existent_key".to_string()], 12345).unwrap();
        assert_eq!(marked, 0);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_upsert_modified_record_resets_synced_at() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_vault_mod_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);

        let mut rec = create_test_record("mail_mod_1", 1000);
        rec.damage_pct = 0;
        rec.items = vec![];
        assert!(vault.upsert(rec.clone()));

        // Mark it synced
        vault.mark_records_synced(&["id:mail_mod_1".to_string()], 1700000000).unwrap();
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 0);

        // Upsert identical record -> modified is false -> returns false
        assert!(!vault.upsert(rec.clone()));
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 0);

        // Upsert with enriched items and damage_pct -> modified is true -> returns true & resets synced_at to NULL!
        let mut updated = rec.clone();
        updated.damage_pct = 50;
        updated.items = vec![crate::model::ItemDrop {
            itype: 1,
            sub_type: 1,
            value: 10,
            pic: "".into(),
            name_vi: "Item".into(),
            name_en: "Item".into(),
            category: "Loot".into(),
            sprites: vec![],
        }];
        assert!(vault.upsert(updated));

        // Now it must be unsynced again
        let unsynced = vault.get_unsynced_records(10).unwrap();
        assert_eq!(unsynced.len(), 1);
        assert_eq!(unsynced[0].1.damage_pct, 50);
        assert_eq!(unsynced[0].1.items.len(), 1);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_count_and_delete_records_except_uids() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_del_non_main_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);

        let mut r1 = create_test_record("mail_del_001", 1000);
        r1.account_id = "122980539".into();
        let mut r2 = create_test_record("mail_del_002", 2000);
        r2.account_id = "60200655".into();
        let mut r3 = create_test_record("mail_del_003", 3000);
        r3.account_id = "player_139825469".into();

        vault.upsert(r1);
        vault.upsert(r2);
        vault.upsert(r3);

        let main_uids = vec!["122980539".to_string()];
        let non_main_cnt = vault.count_records_except_uids(&main_uids);
        assert_eq!(non_main_cnt, 2);

        let (deleted, deleted_keys) = vault.delete_records_except_uids(&main_uids);
        assert_eq!(deleted, 2);
        assert_eq!(deleted_keys.len(), 2);

        assert_eq!(vault.total_count(), 1);
        let remaining = vault.get_records();
        assert_eq!(remaining[0].account_id, "122980539");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_pvp_record_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_pvp_vault_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);

        let mut rec = create_test_record("pvp_mail_001", 5000);
        rec.battle_type = "pvp".to_string();
        rec.pvp_combat_type = "open-field".to_string();
        rec.primary_commander_id = 198;
        rec.primary_commander_name = "Liu Che".to_string();
        rec.secondary_commander_id = 140;
        rec.secondary_commander_name = "Joan Prime".to_string();
        rec.target_primary_commander_id = 179;
        rec.target_primary_commander_name = "Zhuge Liang".to_string();
        rec.target_secondary_commander_id = 6;
        rec.target_secondary_commander_name = "Yi Seong-Gye".to_string();
        rec.kp_gained = 350_000.0;
        rec.kp_lost = 120_000.0;
        rec.dead_dealt = 1000;
        rec.dead_taken = 200;
        rec.severely_wounded_dealt = 15000;
        rec.severely_wounded_taken = 5000;

        assert!(vault.upsert(rec));

        let pvp_list = vault.query_latest_filtered(FilterMode::PvP, 10);
        assert_eq!(pvp_list.len(), 1);
        let r = &pvp_list[0];
        assert_eq!(r.primary_commander_id, 198);
        assert_eq!(r.primary_commander_name, "Liu Che");
        assert_eq!(r.secondary_commander_id, 140);
        assert_eq!(r.secondary_commander_name, "Joan Prime");
        assert_eq!(r.target_primary_commander_id, 179);
        assert_eq!(r.target_primary_commander_name, "Zhuge Liang");
        assert_eq!(r.target_secondary_commander_id, 6);
        assert_eq!(r.target_secondary_commander_name, "Yi Seong-Gye");
        assert_eq!(r.kp_gained, 350_000.0);
        assert_eq!(r.kp_lost, 120_000.0);
        assert_eq!(r.dead_dealt, 1000);
        assert_eq!(r.dead_taken, 200);
        assert_eq!(r.severely_wounded_dealt, 15000);
        assert_eq!(r.severely_wounded_taken, 5000);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_backup_binary_bytes_path_traversal_rejected() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_traversal_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let vault = MailVault::new(&temp_dir);

        let data = vec![0xFF, 0x01, 0x02];
        assert!(vault.backup_binary_bytes("Persistent.Mail.123", &data).is_ok());
        assert!(vault.backup_binary_bytes("../Persistent.Mail.123", &data).is_err());
        assert!(vault.backup_binary_bytes("Persistent.Mail.123/../../hack", &data).is_err());
        assert!(vault.backup_binary_bytes("Persistent.Mail.123\\..\\hack", &data).is_err());
        assert!(vault.backup_binary_bytes("NotMail.123", &data).is_err());
        assert!(vault.backup_binary_bytes("Persistent.Mail.123", &[]).is_err());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fast_skip_index_handles_accounts_and_ignored_files() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_fast_skip_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);
        let mut vault = MailVault::new(&temp_dir);

        let with_acc = BattleRecord {
            filename: "Persistent.Mail.1001".into(),
            mail_id: "1001".into(),
            battle_type: "motte".into(),
            time_raw: 1_000,
            account_id: "player_111".into(),
            ..Default::default()
        };
        let without_acc = BattleRecord {
            filename: "Persistent.Mail.1002".into(),
            mail_id: "1002".into(),
            battle_type: "motte".into(),
            time_raw: 2_000,
            account_id: String::new(),
            ..Default::default()
        };
        vault.upsert_batch(vec![with_acc, without_acc]);
        vault.mark_files_ignored(&[("Persistent.Mail.1003".to_string(), "player_999".to_string())]);

        let idx = vault.load_fast_skip_index();
        assert!(idx.should_skip("Persistent.Mail.1001", &["111"]));
        assert!(!idx.should_skip("Persistent.Mail.1002", &["111"]));
        assert!(idx.should_skip("Persistent.Mail.1003", &["111"]));
        assert!(!idx.should_skip("Persistent.Mail.1003", &[]));
        assert!(!idx.should_skip("Persistent.Mail.9999", &["111"]));

        let _ = fs::remove_dir_all(&temp_dir);
    }

