use std::time::Duration;

use crate::model::BattleRecord;
use super::validate_supabase_credentials;

pub fn refresh_session(
    supabase_url: &str,
    anon_key: &str,
    refresh_token: &str,
    timeout: Option<Duration>,
) -> Result<(String, String), String> {
    validate_supabase_credentials(supabase_url, anon_key)?;
    let url = format!("{}/auth/v1/token?grant_type=refresh_token", supabase_url.trim_end_matches('/'));
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(15));
    let agent = ureq::builder()
        .timeout(effective_timeout)
        .build();
    let resp: serde_json::Value = agent
        .post(&url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", anon_key))
        .send_json(serde_json::json!({
            "grant_type": "refresh_token",
            "refresh_token": refresh_token
        }))
        .map_err(|e| format_cloud_error(e, "Làm mới phiên thất bại"))?
        .into_json()
        .map_err(|e| format!("Lỗi phân tích dữ liệu phiên: {}", e))?;

    let new_access = resp
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing access_token in refresh response".to_string())?
        .to_string();
    let new_refresh = resp
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or(refresh_token)
        .to_string();

    Ok((new_access, new_refresh))
}

pub fn upload_user_settings(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    settings: &crate::model::UserCloudSettings,
    timeout: Option<Duration>,
) -> Result<(), String> {
    if supabase_url.is_empty() || anon_key.is_empty() || access_token.is_empty() {
        return Ok(());
    }
    let url = format!("{}/auth/v1/user", supabase_url.trim_end_matches('/'));
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(10));
    let agent = ureq::builder()
        .timeout_connect(Duration::from_secs(5))
        .timeout(effective_timeout)
        .build();

    let body = serde_json::json!({
        "data": {
            "rok_settings": settings
        }
    });

    let resp = agent
        .put(&url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", access_token))
        .set("Content-Type", "application/json")
        .send_json(body);

    match resp {
        Ok(_) => Ok(()),
        Err(e) => Err(format_cloud_error(e, "Lỗi lưu cấu hình lên cloud")),
    }
}

pub fn fetch_user_settings(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    timeout: Option<Duration>,
) -> Result<Option<crate::model::UserCloudSettings>, String> {
    if supabase_url.is_empty() || anon_key.is_empty() || access_token.is_empty() {
        return Ok(None);
    }
    let url = format!("{}/auth/v1/user", supabase_url.trim_end_matches('/'));
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(10));
    let agent = ureq::builder()
        .timeout_connect(Duration::from_secs(5))
        .timeout(effective_timeout)
        .build();

    let resp = agent
        .get(&url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", access_token))
        .call();

    match resp {
        Ok(r) => {
            let val: serde_json::Value = r
                .into_json()
                .map_err(|e| format!("Parse user json error: {}", e))?;
            let settings_val = val
                .get("user_metadata")
                .or_else(|| val.get("raw_user_meta_data"))
                .and_then(|m| m.get("rok_settings"));

            if let Some(s) = settings_val {
                if !s.is_null() {
                    let parsed: crate::model::UserCloudSettings = serde_json::from_value(s.clone())
                        .map_err(|e| format!("Parse rok_settings error: {}", e))?;
                    return Ok(Some(parsed));
                }
            }
            Ok(None)
        }
        Err(e) => Err(format_cloud_error(e, "Lỗi tải cấu hình từ cloud")),
    }
}

pub(super) fn extract_safe_message(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = val.get("message").and_then(|m| m.as_str()) {
            return msg.to_string();
        }
        if let Some(msg) = val.get("error_description").and_then(|m| m.as_str()) {
            return msg.to_string();
        }
    }
    String::new()
}

pub(super) fn format_cloud_error(err: ureq::Error, context: &str) -> String {
    match err {
        ureq::Error::Status(401, _) => {
            "Token phiên làm việc đã hết hạn. Vui lòng đăng nhập lại Google.".to_string()
        }
        ureq::Error::Status(403, res) => {
            let body = res.into_string().unwrap_or_default();
            let msg = extract_safe_message(&body);
            if msg.is_empty() {
                format!("{context}: Bị từ chối truy cập (HTTP 403). Vui lòng kiểm tra quyền bảng / RLS policy.")
            } else {
                format!("{context}: Bị từ chối (HTTP 403) - {msg}")
            }
        }
        ureq::Error::Status(404, _) => {
            format!("{context}: Không tìm thấy bảng dữ liệu (HTTP 404).")
        }
        ureq::Error::Status(code, res) => {
            let body = res.into_string().unwrap_or_default();
            let msg = extract_safe_message(&body);
            if msg.is_empty() {
                format!("{context}: Lỗi máy chủ Cloud (HTTP {code}).")
            } else {
                format!("{context} (HTTP {code}): {msg}")
            }
        }
        ureq::Error::Transport(t) => {
            format!("{context}: Lỗi kết nối mạng ({:?}). Vui lòng kiểm tra kết nối Internet.", t.kind())
        }
    }
}

pub(crate) fn is_retryable_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    // Non-retryable errors: client errors, auth/permissions, DB issues, user mismatch
    if lower.contains("400")
        || lower.contains("401")
        || lower.contains("403")
        || lower.contains("404")
        || lower.contains("chưa đăng nhập")
        || lower.contains("chưa cấu hình")
        || lower.contains("invalidurl")
        || lower.contains("không khớp")
        || lower.contains("hết hạn")
        || lower.contains("từ chối")
        || lower.contains("sqlite")
    {
        return false;
    }
    // Retryable: transient network drops, connection timeouts, 5xx server errors, rate limiting (429)
    lower.contains("kết nối")
        || lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("transport")
        || lower.contains("network")
        || lower.contains("dns")
        || lower.contains("refused")
        || lower.contains("500")
        || lower.contains("502")
        || lower.contains("503")
        || lower.contains("504")
        || lower.contains("429")
}

pub fn build_report_record_payload(
    user_id: &str,
    dedup_key: &str,
    record: &BattleRecord,
) -> serde_json::Value {
    serde_json::json!({
        "user_id": user_id,
        "dedup_key": dedup_key,
        "mail_id": record.mail_id,
        "battle_type": record.battle_type,
        "time_raw": record.time_raw,
        "time_utc": record.time_utc,
        "data": serde_json::to_value(record).unwrap_or(serde_json::Value::Null),
    })
}

pub fn upload_report_records_batch(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    user_id: &str,
    records: &[(String, BattleRecord)],
    timeout: Option<Duration>,
) -> Result<usize, String> {
    if records.is_empty() {
        return Ok(0);
    }
    validate_supabase_credentials(supabase_url, anon_key)?;

    let payloads: Vec<serde_json::Value> = records
        .iter()
        .map(|(dedup_key, rec)| build_report_record_payload(user_id, dedup_key, rec))
        .collect();

    let url = format!("{}/rest/v1/report_records?on_conflict=user_id,dedup_key", supabase_url.trim_end_matches('/'));
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(15));
    let agent = ureq::builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout(effective_timeout)
        .build();

    let resp = agent
        .post(&url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", access_token))
        .set("Prefer", "resolution=merge-duplicates")
        .send_json(serde_json::Value::Array(payloads));

    match resp {
        Ok(_) => Ok(records.len()),
        Err(ureq::Error::Status(404, _)) => Err(
            "Bảng report_records chưa được khởi tạo trên Supabase (HTTP 404). Vui lòng chạy file migration SQL.".to_string(),
        ),
        Err(e) => Err(format_cloud_error(e, "Lỗi tải bản ghi lên cloud")),
    }
}

pub fn delete_report_records_batch(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    user_id: &str,
    dedup_keys: &[String],
    timeout: Option<Duration>,
) -> Result<usize, String> {
    if dedup_keys.is_empty() {
        return Ok(0);
    }
    validate_supabase_credentials(supabase_url, anon_key)?;
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(15));
    let agent = ureq::builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout(effective_timeout)
        .build();

    let mut total_deleted = 0;
    for chunk in dedup_keys.chunks(50) {
        let keys_filter = chunk
            .iter()
            .map(|k| format!("\"{}\"", k))
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "{}/rest/v1/report_records?user_id=eq.{}&dedup_key=in.({})",
            supabase_url.trim_end_matches('/'),
            user_id,
            keys_filter
        );
        let resp = agent
            .delete(&url)
            .set("apikey", anon_key)
            .set("Authorization", &format!("Bearer {}", access_token))
            .call();

        match resp {
            Ok(_) => total_deleted += chunk.len(),
            Err(e) => return Err(format_cloud_error(e, "Lỗi xóa bản ghi trên cloud")),
        }
    }
    Ok(total_deleted)
}

pub fn fetch_report_records_page(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    user_id: &str,
    limit: usize,
    offset: usize,
    timeout: Option<Duration>,
) -> Result<(Vec<BattleRecord>, bool), String> {
    validate_supabase_credentials(supabase_url, anon_key)?;
    let url = format!(
        "{}/rest/v1/report_records?user_id=eq.{}&select=data&order=time_raw.asc,dedup_key.asc&limit={}&offset={}",
        supabase_url.trim_end_matches('/'),
        user_id,
        limit,
        offset
    );
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(15));
    let agent = ureq::builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout(effective_timeout)
        .build();

    let resp = match agent
        .get(&url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", access_token))
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => {
            return Err(
                "Bảng report_records chưa được khởi tạo trên Supabase (HTTP 404). Vui lòng chạy file migration SQL.".to_string(),
            );
        }
        Err(e) => return Err(format_cloud_error(e, "Lỗi tải bản ghi từ cloud")),
    };

    let val: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Parse JSON error: {}", e))?;

    let rows = val
        .as_array()
        .ok_or_else(|| "Phản hồi từ cloud không hợp lệ (không phải mảng)".to_string())?;

    let mut records = Vec::with_capacity(rows.len());
    for row in rows {
        let data = row
            .get("data")
            .ok_or_else(|| "Dòng thiếu trường data".to_string())?;
        let rec: BattleRecord = serde_json::from_value(data.clone())
            .map_err(|e| format!("Giải mã BattleRecord thất bại: {}", e))?;
        records.push(rec);
    }

    let has_more = limit > 0 && rows.len() == limit;
    Ok((records, has_more))
}

pub fn check_legacy_user_vault(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    timeout: Option<Duration>,
) -> Result<Option<Vec<BattleRecord>>, String> {
    validate_supabase_credentials(supabase_url, anon_key)?;
    let url = format!("{}/rest/v1/user_vaults?select=vault_data", supabase_url.trim_end_matches('/'));
    let effective_timeout = timeout.unwrap_or(Duration::from_secs(15));
    let agent = ureq::builder()
        .timeout_connect(Duration::from_secs(10))
        .timeout(effective_timeout)
        .build();

    let resp = match agent
        .get(&url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", access_token))
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(e) => return Err(format_cloud_error(e, "Lỗi kiểm tra legacy user_vaults")),
    };

    let val: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Parse JSON error: {}", e))?;

    let rows = val
        .as_array()
        .ok_or_else(|| "Phản hồi từ cloud không hợp lệ".to_string())?;

    if rows.is_empty() {
        return Ok(None);
    }

    let first_row = &rows[0];
    let vault_data = match first_row.get("vault_data") {
        Some(v) if !v.is_null() => v,
        _ => return Ok(None),
    };

    if let Ok(storage_data) = serde_json::from_value::<crate::vault::VaultStorageData>(vault_data.clone()) {
        if storage_data.records.is_empty() {
            return Ok(None);
        }
        return Ok(Some(storage_data.records));
    }

    if let Ok(records) = serde_json::from_value::<Vec<BattleRecord>>(vault_data.clone()) {
        if records.is_empty() {
            return Ok(None);
        }
        return Ok(Some(records));
    }

    Err("Dữ liệu legacy user_vaults không đúng định dạng".to_string())
}
