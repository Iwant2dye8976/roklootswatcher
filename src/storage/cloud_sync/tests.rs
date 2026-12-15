use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use crate::model::BattleRecord;
use super::api::extract_safe_message;
use super::oauth::{generate_secure_state, read_http_request, urlencoding_decode};
use super::*;


    #[test]
    fn test_parse_params() {
        let raw = "access_token=secret_123&token_type=bearer&expires_in=3600&user=test%40gmail.com";
        let params = parse_params(raw);
        assert_eq!(params.get("access_token").unwrap(), "secret_123");
        assert_eq!(params.get("user").unwrap(), "test@gmail.com");
    }

    #[test]
    fn test_urlencoding_decode() {
        assert_eq!(urlencoding_decode("hello+world"), "hello world");
        assert_eq!(urlencoding_decode("foo%20bar%21"), "foo bar!");
        assert_eq!(urlencoding_decode("Vi%E1%BB%87t%20Nam"), "Việt Nam");
    }

    #[test]
    fn test_credentials_defined() {
        let _ = DEFAULT_SUPABASE_URL;
        let _ = DEFAULT_SUPABASE_ANON_KEY;
    }

    #[test]
    fn test_extract_safe_message() {
        let json = r#"{"code":"42501","details":null,"hint":null,"message":"permission denied for table user_vaults"}"#;
        assert_eq!(extract_safe_message(json), "permission denied for table user_vaults");
        assert_eq!(extract_safe_message("invalid json"), "");
    }

    #[test]
    fn test_generate_secure_state() {
        let s1 = generate_secure_state();
        let s2 = generate_secure_state();
        assert_eq!(s1.len(), 32);
        assert_eq!(s2.len(), 32);
        assert_ne!(s1, s2, "State tokens must be unique and non-empty");
    }

    #[test]
    fn test_restore_vault_schema_validation_rejects_corrupted() {
        let invalid_json = serde_json::json!({
            "invalid_field": 123
        });
        let result = serde_json::from_value::<crate::vault::VaultStorageData>(invalid_json);
        assert!(result.is_err(), "Must reject non-VaultStorageData payload");
    }

    #[test]
    fn test_process_loopback_token_request_success() {
        let req = "GET /token?app_state=safe_state_123&access_token=at_abc&refresh_token=rt_xyz HTTP/1.1\r\nOrigin: null\r\n\r\n";
        let res = process_loopback_token_request(req, "safe_state_123");
        assert_eq!(
            res,
            LoopbackTokenOutcome::Success {
                access_token: "at_abc".to_string(),
                refresh_token: "rt_xyz".to_string(),
            }
        );
    }

    #[test]
    fn test_process_loopback_token_request_post_body_success() {
        let req = "POST /token HTTP/1.1\r\nOrigin: null\r\nContent-Type: application/x-www-form-urlencoded\r\n\r\napp_state=safe_state_123&access_token=at_post&refresh_token=rt_post";
        let res = process_loopback_token_request(req, "safe_state_123");
        assert_eq!(
            res,
            LoopbackTokenOutcome::Success {
                access_token: "at_post".to_string(),
                refresh_token: "rt_post".to_string(),
            }
        );
    }

    #[test]
    fn test_process_loopback_token_request_invalid_origin() {
        let req = "GET /token?app_state=safe_state_123&access_token=at_abc HTTP/1.1\r\nOrigin: https://evil.com\r\n\r\n";
        let res = process_loopback_token_request(req, "safe_state_123");
        assert!(matches!(res, LoopbackTokenOutcome::Error { status_code: 403, .. }));
    }

    #[test]
    fn test_process_loopback_token_request_invalid_state() {
        let req = "GET /token?app_state=wrong_state&access_token=at_abc HTTP/1.1\r\n\r\n";
        let res = process_loopback_token_request(req, "safe_state_123");
        assert!(matches!(res, LoopbackTokenOutcome::Error { status_code: 403, .. }));
    }

    #[test]
    fn test_start_google_login_cancelled_immediately() {
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let res = start_google_login("https://example.supabase.co", "anon_key", Some(&cancel));
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("Đã hủy đăng nhập"));
    }

    #[test]
    fn test_start_google_login_rejects_unsafe_scheme() {
        let res = start_google_login("javascript:alert(1)", "anon_key", None);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("http or https scheme"));

        let res2 = start_google_login("file:///C:/evil.exe", "anon_key", None);
        assert!(res2.is_err());
        assert!(res2.unwrap_err().contains("http or https scheme"));
    }

    #[test]
    fn test_oauth_html_templates_do_not_attempt_tab_closing() {
        let callback_html = render_oauth_callback_html();
        assert!(!callback_html.contains("window.close"), "Callback HTML must not attempt window.close");
        assert!(!callback_html.contains("closeTab"), "Callback HTML must not attempt closeTab");
        assert!(callback_html.contains("Đăng nhập thành công! Bạn có thể đóng tab này"), "Callback HTML must instruct user they can close tab");

        let cancel_html = render_oauth_cancel_html();
        assert!(!cancel_html.contains("window.close"), "Cancel HTML must not attempt window.close");
        assert!(cancel_html.contains("Bạn có thể đóng tab này"), "Cancel HTML must instruct user they can close tab");
    }

    #[test]
    fn test_process_loopback_token_request_oauth_error() {
        let req = "GET /token?app_state=safe_state_123&error=access_denied&error_description=User+cancelled HTTP/1.1\r\n\r\n";
        let res = process_loopback_token_request(req, "safe_state_123");
        match res {
            LoopbackTokenOutcome::Error { status_code, message } => {
                assert_eq!(status_code, 400);
                assert!(message.contains("User cancelled"));
            }
            _ => panic!("Expected error outcome"),
        }
    }

    #[test]
    fn test_process_loopback_token_request_missing_token() {
        let req = "GET /token?app_state=safe_state_123 HTTP/1.1\r\n\r\n";
        let res = process_loopback_token_request(req, "safe_state_123");
        assert!(matches!(res, LoopbackTokenOutcome::Error { status_code: 400, .. }));
    }

    #[test]
    fn test_refresh_session_accepts_timeout_param() {
        let res = refresh_session(
            "https://127.0.0.1:9",
            "dummy_key",
            "dummy_refresh",
            Some(Duration::from_millis(100)),
        );
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("Làm mới phiên thất bại"));
    }

    #[test]
    fn test_build_report_record_payload() {
        let rec = BattleRecord {
            filename: "mail1.txt".into(),
            mail_id: "m123".into(),
            battle_type: "fort".into(),
            time_raw: 1690000000,
            time_utc: "2023-07-22T00:00:00Z".into(),
            time_vn: "2023-07-22 07:00:00".into(),
            target: "Barbarian Fort Level 5".into(),
            target_level: "5".into(),
            talent_add: 0,
            pos_x: 100,
            pos_y: 200,
            damage_pct: 100,
            plunder_tier: 1,
            items: vec![],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };
        let payload = build_report_record_payload("user_abc", "id:m123", &rec);
        assert_eq!(payload["user_id"], "user_abc");
        assert_eq!(payload["dedup_key"], "id:m123");
        assert_eq!(payload["mail_id"], "m123");
        assert_eq!(payload["battle_type"], "fort");
        assert_eq!(payload["time_raw"], 1690000000);
        assert!(payload["data"].is_object());
    }

    fn dummy_record(id: &str) -> BattleRecord {
        BattleRecord {
            filename: format!("{}.txt", id),
            mail_id: id.into(),
            battle_type: "fort".into(),
            time_raw: 1690000000,
            time_utc: "2023-07-22T00:00:00Z".into(),
            time_vn: "2023-07-22 07:00:00".into(),
            target: "Barbarian Fort Level 5".into(),
            target_level: "5".into(),
            talent_add: 0,
            pos_x: 100,
            pos_y: 200,
            damage_pct: 100,
            plunder_tier: 1,
            items: vec![],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        }
    }

    fn spawn_mock_server<F>(handler: F) -> (String, std::thread::JoinHandle<()>)
    where
        F: FnOnce(&str) -> (u16, &'static str, String) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let url = format!("http://{}", addr);
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_bytes = Vec::new();
                let mut buf = [0u8; 1024];
                let mut content_length = 0;
                let mut header_len = None;

                loop {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(_) => break,
                    };
                    req_bytes.extend_from_slice(&buf[..n]);
                    if header_len.is_none() {
                        if let Some(pos) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_len = Some(pos + 4);
                            let headers = String::from_utf8_lossy(&req_bytes[..pos]);
                            for line in headers.lines() {
                                if line.to_ascii_lowercase().starts_with("content-length:") {
                                    if let Some(val) = line.split(':').nth(1) {
                                        content_length = val.trim().parse::<usize>().unwrap_or(0);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(hlen) = header_len {
                        if req_bytes.len() >= hlen + content_length {
                            break;
                        }
                    }
                }

                let req_str = String::from_utf8_lossy(&req_bytes);
                let (status, status_text, body) = handler(&req_str);
                let resp = format!(
                    "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    status,
                    status_text,
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        });
        (url, handle)
    }

    #[test]
    fn test_upload_report_records_batch_empty() {
        let res = upload_report_records_batch(
            "http://127.0.0.1:9",
            "dummy_key",
            "dummy_token",
            "user_1",
            &[],
            Some(Duration::from_millis(50)),
        );
        assert_eq!(res, Ok(0));
    }

    #[test]
    fn test_upload_report_records_batch_success() {
        let (url, handle) = spawn_mock_server(|req| {
            assert!(req.starts_with("POST /rest/v1/report_records?on_conflict=user_id,dedup_key"));
            assert!(req.to_lowercase().contains("prefer: resolution=merge-duplicates"));
            assert!(req.to_lowercase().contains("apikey: test_anon"));
            assert!(req.contains("Bearer test_token"));
            (201, "Created", "[]".to_string())
        });

        let rec1 = dummy_record("m1");
        let rec2 = dummy_record("m2");
        let batch = vec![
            ("id:m1".to_string(), rec1),
            ("id:m2".to_string(), rec2),
        ];

        let res = upload_report_records_batch(
            &url,
            "test_anon",
            "test_token",
            "user_abc",
            &batch,
            Some(Duration::from_secs(2)),
        );
        assert_eq!(res, Ok(2));
        handle.join().unwrap();
    }

    #[test]
    fn test_upload_report_records_batch_404_error() {
        let (url, handle) = spawn_mock_server(|_| {
            (404, "Not Found", r#"{"message":"relation report_records does not exist"}"#.to_string())
        });

        let batch = vec![("id:m1".to_string(), dummy_record("m1"))];
        let res = upload_report_records_batch(
            &url,
            "test_anon",
            "test_token",
            "user_abc",
            &batch,
            Some(Duration::from_secs(2)),
        );
        assert!(res.is_err());
        let err = res.unwrap_err();
        assert!(err.contains("Bảng report_records chưa được khởi tạo"), "Got error: {}", err);
        handle.join().unwrap();
    }

    #[test]
    fn test_delete_report_records_batch_empty() {
        let res = delete_report_records_batch(
            "http://127.0.0.1:9",
            "dummy_key",
            "dummy_token",
            "user_1",
            &[],
            Some(Duration::from_millis(50)),
        );
        assert_eq!(res, Ok(0));
    }

    #[test]
    fn test_delete_report_records_batch_success() {
        let (url, handle) = spawn_mock_server(|req| {
            assert!(req.starts_with("DELETE /rest/v1/report_records?user_id=eq.user_abc&dedup_key=in.("));
            assert!(req.to_lowercase().contains("apikey: test_anon"));
            assert!(req.contains("Bearer test_token"));
            (204, "No Content", "".to_string())
        });

        let keys = vec!["id:m1".to_string(), "id:m2".to_string()];
        let res = delete_report_records_batch(
            &url,
            "test_anon",
            "test_token",
            "user_abc",
            &keys,
            Some(Duration::from_secs(2)),
        );
        assert_eq!(res, Ok(2));
        handle.join().unwrap();
    }

    #[test]
    fn test_fetch_report_records_page_success() {
        let rec1 = dummy_record("m1");
        let rec2 = dummy_record("m2");
        let rows_json = serde_json::to_string(&vec![
            serde_json::json!({ "data": rec1 }),
            serde_json::json!({ "data": rec2 }),
        ]).unwrap();

        let (url, handle) = spawn_mock_server(move |req| {
            assert!(req.starts_with("GET /rest/v1/report_records?user_id=eq.user_123&select=data&order=time_raw.asc,dedup_key.asc&limit=2&offset=0"));
            assert!(req.to_lowercase().contains("apikey: test_anon"));
            assert!(req.contains("Bearer test_token"));
            (200, "OK", rows_json)
        });

        let res = fetch_report_records_page(
            &url,
            "test_anon",
            "test_token",
            "user_123",
            2,
            0,
            Some(Duration::from_secs(2)),
        );
        let (records, has_more) = res.expect("Should succeed");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].mail_id, "m1");
        assert_eq!(records[1].mail_id, "m2");
        assert!(has_more, "When records.len() == limit, has_more should be true");
        handle.join().unwrap();
    }

    #[test]
    fn test_fetch_report_records_page_partial_has_more_false() {
        let rec1 = dummy_record("m1");
        let rows_json = serde_json::to_string(&vec![
            serde_json::json!({ "data": rec1 }),
        ]).unwrap();

        let (url, handle) = spawn_mock_server(move |_| {
            (200, "OK", rows_json)
        });

        let res = fetch_report_records_page(
            &url,
            "test_anon",
            "test_token",
            "user_123",
            5,
            0,
            Some(Duration::from_secs(2)),
        );
        let (records, has_more) = res.expect("Should succeed");
        assert_eq!(records.len(), 1);
        assert!(!has_more, "When records.len() < limit, has_more should be false");
        handle.join().unwrap();
    }

    #[test]
    fn test_fetch_report_records_page_404() {
        let (url, handle) = spawn_mock_server(|_| {
            (404, "Not Found", r#"{"message":"relation not found"}"#.to_string())
        });

        let res = fetch_report_records_page(
            &url,
            "test_anon",
            "test_token",
            "user_123",
            10,
            0,
            Some(Duration::from_secs(2)),
        );
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("Bảng report_records chưa được khởi tạo"));
        handle.join().unwrap();
    }

    #[test]
    fn test_check_legacy_user_vault() {
        // Case 1: 404 returns Ok(None)
        let (url404, h404) = spawn_mock_server(|_| {
            (404, "Not Found", "{}".to_string())
        });
        let res = check_legacy_user_vault(&url404, "k", "t", Some(Duration::from_secs(2)));
        assert!(matches!(res, Ok(None)));
        h404.join().unwrap();

        // Case 2: empty array returns Ok(None)
        let (url_empty, h_empty) = spawn_mock_server(|_| {
            (200, "OK", "[]".to_string())
        });
        let res = check_legacy_user_vault(&url_empty, "k", "t", Some(Duration::from_secs(2)));
        assert!(matches!(res, Ok(None)));
        h_empty.join().unwrap();

        // Case 3: legacy data with VaultStorageData
        let rec = dummy_record("m_legacy");
        let storage = crate::vault::VaultStorageData {
            version: 1,
            last_updated: "2026-01-01".into(),
            total_records: 1,
            records: vec![rec],
        };
        let body = serde_json::to_string(&vec![serde_json::json!({
            "vault_data": storage
        })]).unwrap();

        let (url_data, h_data) = spawn_mock_server(move |_| {
            (200, "OK", body)
        });
        let res = check_legacy_user_vault(&url_data, "k", "t", Some(Duration::from_secs(2)));
        let records = res.expect("Should succeed").expect("Should have records");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].mail_id, "m_legacy");
        h_data.join().unwrap();
    }

    #[test]
    fn test_sync_worker_spawn_and_shutdown() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_worker_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let vault = std::sync::Arc::new(crate::vault::MailVault::new(&temp_dir));
        let cfg = crate::model::CloudAuthConfig::default();
        let worker = spawn_sync_worker(vault, cfg);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    fn spawn_multi_mock_server<F>(mut handler: F, count: usize) -> (String, std::thread::JoinHandle<()>)
    where
        F: FnMut(&str) -> (u16, &'static str, String) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let url = format!("http://{}", addr);
        let handle = std::thread::spawn(move || {
            for _ in 0..count {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut req_bytes = Vec::new();
                    let mut buf = [0u8; 1024];
                    let mut content_length = 0;
                    let mut header_len = None;

                    loop {
                        let n = match stream.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => n,
                            Err(_) => break,
                        };
                        req_bytes.extend_from_slice(&buf[..n]);
                        if header_len.is_none() {
                            if let Some(pos) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                                header_len = Some(pos + 4);
                                let headers = String::from_utf8_lossy(&req_bytes[..pos]);
                                for line in headers.lines() {
                                    if line.to_ascii_lowercase().starts_with("content-length:") {
                                        if let Some(val) = line.split(':').nth(1) {
                                            content_length = val.trim().parse::<usize>().unwrap_or(0);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(hlen) = header_len {
                            if req_bytes.len() >= hlen + content_length {
                                break;
                            }
                        }
                    }

                    let req_str = String::from_utf8_lossy(&req_bytes);
                    let (status, status_text, body) = handler(&req_str);
                    let resp = format!(
                        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        status,
                        status_text,
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                }
            }
        });
        (url, handle)
    }

    #[test]
    fn test_sync_worker_sync_now_success() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_worker_now_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_sync_1"));
        vault_inst.upsert(dummy_record("m_sync_2"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|req| {
            assert!(req.starts_with("POST /rest/v1/report_records?on_conflict=user_id,dedup_key"));
            (201, "Created", "[]".to_string())
        }, 1);

        let cfg = crate::model::CloudAuthConfig {
            supabase_url: Some(url),
            anon_key: Some("test_anon".into()),
            access_token: Some("test_tok".into()),
            user_id: Some("user_sync_test".into()),
            ..Default::default()
        };

        let worker = spawn_sync_worker(vault.clone(), cfg);
        assert_eq!(worker.state.read().unwrap().pending_records_count, 2);

        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().pending_records_count == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert_eq!(worker.state.read().unwrap().pending_records_count, 0);
        assert!(worker.state.read().unwrap().last_sync_time.is_some());
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 0);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_debounce_trigger_delta() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_debounce_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_deb"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|req| {
            assert!(req.starts_with("POST /rest/v1/report_records"));
            (201, "Created", "[]".to_string())
        }, 1);

        let cfg = crate::model::CloudAuthConfig {
            supabase_url: Some(url),
            anon_key: Some("test_anon".into()),
            access_token: Some("test_tok".into()),
            user_id: Some("user_deb_test".into()),
            auto_backup: true,
            backup_on_exit: false,
            ..Default::default()
        };

        let worker = spawn_sync_worker(vault.clone(), cfg);
        worker.tx.send(SyncCommand::TriggerDelta).unwrap();

        // After 200ms, 5s debounce has not elapsed, still pending
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(worker.state.read().unwrap().pending_records_count, 1);
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 1);

        // Explicit SyncNow flushes immediately without waiting for 5s debounce
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().pending_records_count == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert_eq!(worker.state.read().unwrap().pending_records_count, 0);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_restore_success() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_worker_res_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let vault = std::sync::Arc::new(crate::vault::MailVault::new(&temp_dir));

        let rec1 = dummy_record("m_res_1");
        let rec2 = dummy_record("m_res_2");
        let body = serde_json::to_string(&vec![
            serde_json::json!({ "data": rec1 }),
            serde_json::json!({ "data": rec2 }),
        ]).unwrap();

        let (url, handle) = spawn_multi_mock_server(move |req| {
            assert!(req.starts_with("GET /rest/v1/report_records?user_id=eq.user_res_test"));
            (200, "OK", body.clone())
        }, 1);

        let cfg = crate::model::CloudAuthConfig {
            supabase_url: Some(url),
            anon_key: Some("test_anon".into()),
            access_token: Some("test_tok".into()),
            user_id: Some("user_res_test".into()),
            ..Default::default()
        };

        let worker = spawn_sync_worker(vault.clone(), cfg);
        let (res_tx, res_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Restore(res_tx)).unwrap();

        let outcome = res_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        assert_eq!(outcome, Ok(2));

        assert_eq!(vault.get_records().len(), 2);
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 0);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_restore_legacy_fallback() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_worker_leg_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let vault = std::sync::Arc::new(crate::vault::MailVault::new(&temp_dir));

        let leg_rec = dummy_record("m_legacy_1");
        let leg_body = serde_json::to_string(&vec![
            serde_json::json!({
                "vault_data": {
                    "version": 1,
                    "last_updated": "2026-01-01",
                    "total_records": 1,
                    "records": [leg_rec]
                }
            })
        ]).unwrap();

        let (url, handle) = spawn_multi_mock_server(move |req| {
            if req.starts_with("GET /rest/v1/report_records") {
                (200, "OK", "[]".to_string())
            } else if req.starts_with("GET /rest/v1/user_vaults") {
                (200, "OK", leg_body.clone())
            } else {
                (404, "Not Found", "".to_string())
            }
        }, 2);

        let mut cfg = crate::model::CloudAuthConfig::default();
        cfg.supabase_url = Some(url);
        cfg.anon_key = Some("test_anon".into());
        cfg.access_token = Some("test_tok".into());
        cfg.user_id = Some("user_legacy_test".into());
        cfg.backup_on_exit = false;

        let worker = spawn_sync_worker(vault.clone(), cfg);
        let (res_tx, res_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Restore(res_tx)).unwrap();

        let outcome = res_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        assert_eq!(outcome, Ok(1));
        assert_eq!(vault.get_records().len(), 1);
        assert_eq!(vault.get_records()[0].mail_id, "m_legacy_1");
        let (total, unsynced) = vault.get_sync_counts().unwrap();
        assert_eq!(total, 1);
        assert_eq!(unsynced, 1);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_auto_refresh_on_401() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_worker_401_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_401"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|req| {
            if req.starts_with("POST /rest/v1/report_records") && req.contains("Bearer expired_tok") {
                (401, "Unauthorized", r#"{"message":"JWT expired"}"#.to_string())
            } else if req.starts_with("POST /auth/v1/token") {
                (200, "OK", r#"{"access_token":"refreshed_tok","refresh_token":"refreshed_rt"}"#.to_string())
            } else if req.starts_with("POST /rest/v1/report_records") && req.contains("Bearer refreshed_tok") {
                (201, "Created", "[]".to_string())
            } else {
                (500, "Error", "".to_string())
            }
        }, 3);

        let mut cfg = crate::model::CloudAuthConfig::default();
        cfg.supabase_url = Some(url);
        cfg.anon_key = Some("test_anon".into());
        cfg.access_token = Some("expired_tok".into());
        cfg.refresh_token = Some("valid_rt".into());
        cfg.user_id = Some("user_401_test".into());

        let worker = spawn_sync_worker(vault.clone(), cfg);
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().pending_records_count == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert_eq!(worker.state.read().unwrap().pending_records_count, 0);
        assert!(worker.state.read().unwrap().last_error.is_none());
        assert_eq!(
            worker.state.read().unwrap().new_tokens,
            Some(("refreshed_tok".to_string(), "refreshed_rt".to_string()))
        );

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_account_mismatch() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_mismatch_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.set_cloud_user_id("account_A").unwrap();
        let vault = std::sync::Arc::new(vault_inst);

        let mut cfg = crate::model::CloudAuthConfig::default();
        cfg.supabase_url = Some("http://127.0.0.1:9".into());
        cfg.anon_key = Some("anon".into());
        cfg.access_token = Some("tok".into());
        cfg.user_id = Some("account_B".into());

        let worker = spawn_sync_worker(vault, cfg);
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().last_error.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        let err = worker.state.read().unwrap().last_error.clone().unwrap();
        assert!(err.contains("không khớp với tài khoản đã đồng bộ trước đó"), "Err was: {}", err);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_retry_backoff_on_network_failure() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_backoff_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_fail"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|_| {
            (500, "Internal Server Error", r#"{"message":"Database down"}"#.to_string())
        }, 1);

        let mut cfg = crate::model::CloudAuthConfig::default();
        cfg.supabase_url = Some(url);
        cfg.anon_key = Some("test_anon".into());
        cfg.access_token = Some("test_tok".into());
        cfg.user_id = Some("user_fail_test".into());

        let worker = spawn_sync_worker(vault, cfg);
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().last_error.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert!(worker.state.read().unwrap().last_error.is_some());
        assert_eq!(worker.state.read().unwrap().retry_in_secs, Some(2));

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_auto_retry_fires_after_backoff() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_autoretry_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_autoretry"));
        let vault = std::sync::Arc::new(vault_inst);

        let attempts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let attempts_clone = attempts.clone();
        let (url, handle) = spawn_multi_mock_server(move |req| {
            if req.starts_with("POST /rest/v1/report_records") {
                let attempt = attempts_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if attempt == 0 {
                    (500, "Internal Server Error", r#"{"message":"Database down"}"#.to_string())
                } else {
                    (201, "Created", "[]".to_string())
                }
            } else {
                (404, "Not Found", "".to_string())
            }
        }, 2);

        let mut cfg = crate::model::CloudAuthConfig::default();
        cfg.supabase_url = Some(url);
        cfg.anon_key = Some("test_anon".into());
        cfg.access_token = Some("test_tok".into());
        cfg.user_id = Some("user_retry_test".into());

        let worker = spawn_sync_worker(vault.clone(), cfg);
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        // 1. Initial attempt fails
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().last_error.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert!(worker.state.read().unwrap().last_error.is_some());
        assert_eq!(worker.state.read().unwrap().retry_in_secs, Some(2));
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 1);

        // 2. Wait for the 2-second backoff to expire; auto-retry fires and succeeds
        let retry_start = std::time::Instant::now();
        while retry_start.elapsed() < std::time::Duration::from_secs(4) {
            if worker.state.read().unwrap().pending_records_count == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        assert_eq!(worker.state.read().unwrap().pending_records_count, 0);
        assert!(worker.state.read().unwrap().last_error.is_none());
        assert_eq!(worker.state.read().unwrap().retry_in_secs, None);
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 0);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_update_config() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_update_cfg_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_cfg_upd"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|req| {
            assert!(req.starts_with("POST /rest/v1/report_records"));
            (201, "Created", "[]".to_string())
        }, 1);

        // Spawn with unconfigured credentials
        let worker = spawn_sync_worker(vault.clone(), crate::model::CloudAuthConfig::default());
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().last_error.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(worker.state.read().unwrap().last_error.as_deref(), Some("Chưa đăng nhập tài khoản Cloud"));

        // Update config with valid credentials
        let mut new_cfg = crate::model::CloudAuthConfig::default();
        new_cfg.supabase_url = Some(url);
        new_cfg.anon_key = Some("test_anon".into());
        new_cfg.access_token = Some("test_tok".into());
        new_cfg.user_id = Some("user_upd_test".into());

        worker.tx.send(SyncCommand::UpdateConfig(new_cfg)).unwrap();
        worker.tx.send(SyncCommand::SyncNow(None)).unwrap();

        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if worker.state.read().unwrap().pending_records_count == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert_eq!(worker.state.read().unwrap().pending_records_count, 0);
        assert!(worker.state.read().unwrap().last_error.is_none());

        // Test logout resets backoff, last_error, new_tokens, and last_sync_time
        if let Ok(mut s) = worker.state.write() {
            s.last_error = Some("Lỗi tạm thời".to_string());
            s.retry_in_secs = Some(30);
            s.new_tokens = Some(("old_acc".to_string(), "old_ref".to_string()));
        }
        let logout_cfg = crate::model::CloudAuthConfig::default();
        worker.tx.send(SyncCommand::UpdateConfig(logout_cfg)).unwrap();
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(1) {
            if worker.state.read().unwrap().last_error.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let st = worker.state.read().unwrap();
        assert!(st.last_error.is_none());
        assert!(st.retry_in_secs.is_none());
        assert!(st.new_tokens.is_none());
        assert!(st.last_sync_time.is_none());
        drop(st);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_worker_restore_legacy_error_propagates() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_leg_err_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let vault = std::sync::Arc::new(crate::vault::MailVault::new(&temp_dir));

        let (url, handle) = spawn_multi_mock_server(|req| {
            if req.starts_with("GET /rest/v1/report_records") {
                (200, "OK", "[]".to_string())
            } else if req.starts_with("GET /rest/v1/user_vaults") {
                (500, "Internal Server Error", r#"{"message":"Corrupt table"}"#.to_string())
            } else {
                (404, "Not Found", "".to_string())
            }
        }, 2);

        let mut cfg = crate::model::CloudAuthConfig::default();
        cfg.supabase_url = Some(url);
        cfg.anon_key = Some("test_anon".into());
        cfg.access_token = Some("test_tok".into());
        cfg.user_id = Some("user_leg_err".into());

        let worker = spawn_sync_worker(vault, cfg);
        let (res_tx, res_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Restore(res_tx)).unwrap();

        let outcome = res_rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        assert!(outcome.is_err(), "Expected error on 500 legacy restore");
        assert!(!worker.state.read().unwrap().is_syncing);
        assert!(!worker.state.read().unwrap().is_restoring);
        assert!(worker.state.read().unwrap().last_error.is_some());

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_is_retryable_error_classification() {
        assert!(!is_retryable_error("Bị từ chối (HTTP 403) - permission denied for table report_records"));
        assert!(!is_retryable_error("HTTP 401 Unauthorized: token expired"));
        assert!(!is_retryable_error("Không tìm thấy bảng dữ liệu (HTTP 404)."));
        assert!(!is_retryable_error("Chưa đăng nhập tài khoản Cloud"));
        assert!(!is_retryable_error("Tài khoản Cloud hiện tại không khớp"));
        assert!(!is_retryable_error("Lỗi SQLite: table locked"));

        assert!(is_retryable_error("Lỗi kết nối mạng: Connection timed out"));
        assert!(is_retryable_error("ureq transport error: network down"));
        assert!(is_retryable_error("Lỗi máy chủ Cloud (HTTP 500)"));
        assert!(is_retryable_error("Lỗi máy chủ Cloud (HTTP 502)"));
        assert!(is_retryable_error("Lỗi máy chủ Cloud (HTTP 503)"));
        assert!(is_retryable_error("HTTP 429 Too Many Requests"));
    }

    #[test]
    fn test_sync_now_with_reply_channel_sends_result() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_now_reply_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_sync_now_1"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|req| {
            assert!(req.starts_with("POST /rest/v1/report_records"));
            (201, "Created", "[]".to_string())
        }, 1);

        let cfg = crate::model::CloudAuthConfig {
            supabase_url: Some(url),
            anon_key: Some("test_anon".into()),
            access_token: Some("test_tok".into()),
            user_id: Some("user_reply_test".into()),
            backup_on_exit: false,
            ..Default::default()
        };

        let worker = spawn_sync_worker(vault.clone(), cfg);
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::SyncNow(Some(reply_tx))).unwrap();

        let outcome = reply_rx.recv_timeout(std::time::Duration::from_secs(3));
        assert!(outcome.is_ok(), "SyncNow must reply on provided channel");
        let count = outcome.unwrap().expect("SyncNow must succeed");
        assert_eq!(count, 1);
        assert_eq!(vault.get_unsynced_records(10).unwrap().len(), 0);

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_sync_now_non_retryable_error_does_not_loop_backoff() {
        let temp_dir = std::env::temp_dir().join(format!("rok_test_sync_403_stop_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);
        let mut vault_inst = crate::vault::MailVault::new(&temp_dir);
        vault_inst.upsert(dummy_record("m_sync_403"));
        let vault = std::sync::Arc::new(vault_inst);

        let (url, handle) = spawn_multi_mock_server(|req| {
            if req.starts_with("POST /rest/v1/report_records") {
                (403, "Forbidden", r#"{"message":"permission denied for table report_records"}"#.to_string())
            } else {
                (404, "Not Found", "".to_string())
            }
        }, 1);

        let cfg = crate::model::CloudAuthConfig {
            supabase_url: Some(url),
            anon_key: Some("test_anon".into()),
            access_token: Some("test_tok".into()),
            user_id: Some("user_403_test".into()),
            backup_on_exit: false,
            ..Default::default()
        };

        let worker = spawn_sync_worker(vault.clone(), cfg);
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::SyncNow(Some(reply_tx))).unwrap();

        let outcome = reply_rx.recv_timeout(std::time::Duration::from_secs(3)).expect("Must reply within timeout");
        assert!(outcome.is_err(), "Must report 403 error");
        let err_msg = outcome.unwrap_err();
        assert!(err_msg.contains("403"));

        // Must NOT schedule retry backoff
        assert_eq!(worker.state.read().unwrap().retry_in_secs, None);
        assert!(worker.state.read().unwrap().last_error.is_some());

        let (ack_tx, ack_rx) = std::sync::mpsc::channel();
        worker.tx.send(SyncCommand::Shutdown(ack_tx)).unwrap();
        assert!(ack_rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok());
        handle.join().unwrap();
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_upload_and_fetch_user_settings() {
        let (url, handle) = spawn_multi_mock_server(|req| {
            if req.starts_with("PUT /auth/v1/user") {
                assert!(req.contains(r#""main_account_uids":["987654"]"#));
                (200, "OK", r#"{"id":"user_test"}"#.to_string())
            } else if req.starts_with("GET /auth/v1/user") {
                (200, "OK", r#"{"id":"user_test","email":"test@example.com","user_metadata":{"rok_settings":{"main_account_uids":["987654"]}}}"#.to_string())
            } else {
                (404, "Not Found", "".to_string())
            }
        }, 2);

        let settings = crate::model::UserCloudSettings {
            main_account_uids: vec!["987654".to_string()],
            ..Default::default()
        };

        let up_res = upload_user_settings(&url, "anon_key", "test_tok", &settings, Some(Duration::from_secs(2)));
        assert!(up_res.is_ok());

        let fetched = fetch_user_settings(&url, "anon_key", "test_tok", Some(Duration::from_secs(2))).unwrap();
        assert_eq!(fetched, Some(settings));
        handle.join().unwrap();
    }

    #[test]
    fn test_validate_supabase_credentials_rejects_empty_and_invalid_scheme() {
        let err_empty = validate_supabase_credentials("", "anon").unwrap_err();
        assert!(err_empty.contains("Chưa cấu hình"));
        assert!(!is_retryable_error(&err_empty));

        let err_key = validate_supabase_credentials("https://example.supabase.co", "").unwrap_err();
        assert!(err_key.contains("Chưa cấu hình"));
        assert!(!is_retryable_error(&err_key));

        let err_scheme = validate_supabase_credentials("ftp://example.supabase.co", "anon").unwrap_err();
        assert!(err_scheme.contains("Chưa cấu hình"));
        assert!(!is_retryable_error(&err_scheme));

        assert!(validate_supabase_credentials("https://example.supabase.co", "anon").is_ok());
    }

    #[test]
    fn test_read_http_request_handles_split_post_body() {
        struct ChunkedReader {
            chunks: Vec<&'static [u8]>,
            idx: usize,
        }
        impl std::io::Read for ChunkedReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.idx >= self.chunks.len() {
                    return Ok(0);
                }
                let c = self.chunks[self.idx];
                self.idx += 1;
                let n = c.len().min(buf.len());
                buf[..n].copy_from_slice(&c[..n]);
                Ok(n)
            }
        }

        let body = "app_state=safe_state_123&access_token=at_chunked&refresh_token=rt_chunked";
        let headers = format!(
            "POST /token HTTP/1.1\r\nOrigin: http://127.0.0.1:8080\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let headers_static: &'static [u8] = Box::leak(headers.into_bytes().into_boxed_slice());
        let mut reader = ChunkedReader {
            chunks: vec![headers_static, &body.as_bytes()[..20], &body.as_bytes()[20..]],
            idx: 0,
        };
        let req = read_http_request(&mut reader);
        let outcome = process_loopback_token_request(&req, "safe_state_123");
        assert_eq!(
            outcome,
            LoopbackTokenOutcome::Success {
                access_token: "at_chunked".to_string(),
                refresh_token: "rt_chunked".to_string(),
            }
        );
    }

