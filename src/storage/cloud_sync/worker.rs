use std::sync::{mpsc, Arc, RwLock};
use std::time::{Duration, Instant};

use crate::model::CloudAuthConfig;
use crate::vault::MailVault;
use super::{
    check_legacy_user_vault, delete_report_records_batch, fetch_report_records_page,
    is_retryable_error, refresh_session, upload_report_records_batch,
    validate_supabase_credentials,
};

#[derive(Debug)]
pub enum SyncCommand {
    TriggerDelta,
    SyncNow(Option<mpsc::Sender<Result<usize, String>>>),
    Restore(mpsc::Sender<Result<usize, String>>),
    DeleteRecords(Vec<String>),
    Shutdown(mpsc::Sender<()>),
    UpdateConfig(CloudAuthConfig),
}

#[derive(Debug, Clone, Default)]
pub struct SyncWorkerState {
    pub is_syncing: bool,
    pub is_restoring: bool,
    pub pending_records_count: usize,
    pub total_records_count: usize,
    pub last_sync_time: Option<String>,
    pub last_error: Option<String>,
    pub retry_in_secs: Option<u64>,
    pub new_tokens: Option<(String, String)>,
}

pub struct SyncWorkerHandle {
    pub tx: mpsc::Sender<SyncCommand>,
    pub state: Arc<RwLock<SyncWorkerState>>,
}

pub fn spawn_sync_worker(vault: Arc<MailVault>, config: CloudAuthConfig) -> SyncWorkerHandle {
    let (tx, rx) = mpsc::channel();
    let state = Arc::new(RwLock::new(SyncWorkerState::default()));

    if let Ok((total, unsynced)) = vault.get_sync_counts() {
        if let Ok(mut s) = state.write() {
            s.total_records_count = total;
            s.pending_records_count = unsynced;
        }
    }

    let worker_state = Arc::clone(&state);
    let _ = std::thread::Builder::new()
        .name("cloud-sync-worker".to_string())
        .spawn(move || {
            run_sync_worker_loop(vault, config, rx, worker_state);
        });

    SyncWorkerHandle { tx, state }
}

fn can_sync_credentials(config: &CloudAuthConfig) -> bool {
    let has_token = config.access_token.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false)
        || config.refresh_token.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let has_user = config.user_id.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    has_token && has_user
}

fn perform_delta_sync(
    vault: &MailVault,
    config: &mut CloudAuthConfig,
    state: &Arc<RwLock<SyncWorkerState>>,
    timeout: Option<Duration>,
    flush_all: bool,
) -> Result<usize, String> {
    let (url, anon_key) = config.get_credentials();
    validate_supabase_credentials(&url, &anon_key)?;
    let user_id = match &config.user_id {
        Some(uid) if !uid.is_empty() => uid.clone(),
        _ => return Err("Chưa cấu hình user_id tài khoản Cloud".to_string()),
    };
    let mut access_token = match &config.access_token {
        Some(tok) if !tok.is_empty() => tok.clone(),
        _ => {
            if let Some(ref ref_tok) = config.refresh_token {
                if let Ok((new_acc, new_ref)) = refresh_session(&url, &anon_key, ref_tok, timeout) {
                    config.access_token = Some(new_acc.clone());
                    config.refresh_token = Some(new_ref.clone());
                    if let Ok(mut s) = state.write() {
                        s.new_tokens = Some((new_acc.clone(), new_ref));
                    }
                    new_acc
                } else {
                    return Err("Chưa đăng nhập tài khoản Cloud".to_string());
                }
            } else {
                return Err("Chưa đăng nhập tài khoản Cloud".to_string());
            }
        }
    };

    if let Ok(Some(existing_uid)) = vault.get_cloud_user_id() {
        if existing_uid != user_id {
            let err = format!(
                "Tài khoản Cloud hiện tại ({}) không khớp với tài khoản đã đồng bộ trước đó ({})",
                user_id, existing_uid
            );
            if let Ok(mut s) = state.write() {
                s.last_error = Some(err.clone());
            }
            return Err(err);
        }
    } else {
        let _ = vault.set_cloud_user_id(&user_id);
    }

    if let Ok(mut s) = state.write() {
        s.is_syncing = true;
    }

    let mut total_uploaded = 0;
    let batch_size = 200;

    loop {
        let records = match vault.get_unsynced_records(batch_size) {
            Ok(r) => r,
            Err(e) => {
                if let Ok(mut s) = state.write() {
                    s.is_syncing = false;
                }
                return Err(format!("Lỗi truy vấn bản ghi chưa đồng bộ từ SQLite: {}", e));
            }
        };

        if records.is_empty() {
            break;
        }

        let mut upload_res = upload_report_records_batch(
            &url,
            &anon_key,
            &access_token,
            &user_id,
            &records,
            timeout,
        );

        if let Err(ref e) = upload_res {
            if e.contains("Token phiên làm việc đã hết hạn") || e.contains("401") {
                if let Some(ref_tok) = &config.refresh_token {
                    if let Ok((new_acc, new_ref)) = refresh_session(&url, &anon_key, ref_tok, timeout) {
                        access_token = new_acc.clone();
                        config.access_token = Some(new_acc.clone());
                        config.refresh_token = Some(new_ref.clone());
                        if let Ok(mut s) = state.write() {
                            s.new_tokens = Some((new_acc.clone(), new_ref));
                        }

                        upload_res = upload_report_records_batch(
                            &url,
                            &anon_key,
                            &new_acc,
                            &user_id,
                            &records,
                            timeout,
                        );
                    }
                }
            }
        }

        match upload_res {
            Ok(count) => {
                let now_ts = chrono::Utc::now().timestamp();
                let keys: Vec<String> = records.into_iter().map(|(k, _)| k).collect();
                let marked = match vault.mark_records_synced(&keys, now_ts) {
                    Ok(m) => m,
                    Err(e) => {
                        let err_msg = format!("Lỗi cập nhật trạng thái đã đồng bộ: {}", e);
                        if let Ok(mut s) = state.write() {
                            s.is_syncing = false;
                            s.last_error = Some(err_msg.clone());
                        }
                        return Err(err_msg);
                    }
                };
                if marked == 0 {
                    break;
                }
                total_uploaded += count;

                if let Ok((total, unsynced)) = vault.get_sync_counts() {
                    if let Ok(mut s) = state.write() {
                        s.total_records_count = total;
                        s.pending_records_count = unsynced;
                        s.last_sync_time = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
                        s.last_error = None;
                        s.retry_in_secs = None;
                    }
                }

                if !flush_all {
                    break;
                }
            }
            Err(e) => {
                if let Ok(mut s) = state.write() {
                    s.is_syncing = false;
                    s.last_error = Some(e.clone());
                }
                return Err(e);
            }
        }
    }

    if let Ok(mut s) = state.write() {
        s.is_syncing = false;
        if let Ok((total, unsynced)) = vault.get_sync_counts() {
            s.total_records_count = total;
            s.pending_records_count = unsynced;
        }
    }

    Ok(total_uploaded)
}

fn perform_restore(
    vault: &MailVault,
    config: &mut CloudAuthConfig,
    state: &Arc<RwLock<SyncWorkerState>>,
) -> Result<usize, String> {
    let (url, anon_key) = config.get_credentials();
    validate_supabase_credentials(&url, &anon_key)?;
    let user_id = match &config.user_id {
        Some(uid) if !uid.is_empty() => uid.clone(),
        _ => return Err("Chưa cấu hình user_id tài khoản Cloud".to_string()),
    };
    let mut access_token = match &config.access_token {
        Some(tok) if !tok.is_empty() => tok.clone(),
        _ => {
            if let Some(ref ref_tok) = config.refresh_token {
                if let Ok((new_acc, new_ref)) = refresh_session(&url, &anon_key, ref_tok, Some(Duration::from_secs(15))) {
                    config.access_token = Some(new_acc.clone());
                    config.refresh_token = Some(new_ref.clone());
                    if let Ok(mut s) = state.write() {
                        s.new_tokens = Some((new_acc.clone(), new_ref));
                    }
                    new_acc
                } else {
                    return Err("Chưa đăng nhập tài khoản Cloud".to_string());
                }
            } else {
                return Err("Chưa đăng nhập tài khoản Cloud".to_string());
            }
        }
    };

    if let Ok(Some(existing_uid)) = vault.get_cloud_user_id() {
        if existing_uid != user_id {
            let err = format!(
                "Tài khoản Cloud hiện tại ({}) không khớp với tài khoản đã đồng bộ trước đó ({})",
                user_id, existing_uid
            );
            if let Ok(mut s) = state.write() {
                s.last_error = Some(err.clone());
            }
            return Err(err);
        }
    } else {
        let _ = vault.set_cloud_user_id(&user_id);
    }

    {
        if let Ok(mut s) = state.write() {
            s.is_syncing = true;
            s.is_restoring = true;
        }
    }

    let mut total_restored = 0;
    let mut offset = 0;
    let limit = 200;
    let now_ts = chrono::Utc::now().timestamp();

    loop {
        let mut page_res = fetch_report_records_page(
            &url,
            &anon_key,
            &access_token,
            &user_id,
            limit,
            offset,
            Some(Duration::from_secs(15)),
        );

        if let Err(ref e) = page_res {
            if e.contains("Token phiên làm việc đã hết hạn") || e.contains("401") {
                if let Some(ref_tok) = &config.refresh_token {
                    if let Ok((new_acc, new_ref)) = refresh_session(&url, &anon_key, ref_tok, Some(Duration::from_secs(15))) {
                        access_token = new_acc.clone();
                        config.access_token = Some(new_acc.clone());
                        config.refresh_token = Some(new_ref.clone());
                        if let Ok(mut s) = state.write() {
                            s.new_tokens = Some((new_acc.clone(), new_ref));
                        }

                        page_res = fetch_report_records_page(
                            &url,
                            &anon_key,
                            &access_token,
                            &user_id,
                            limit,
                            offset,
                            Some(Duration::from_secs(15)),
                        );
                    }
                }
            }
        }

        match page_res {
            Ok((records, has_more)) => {
                let count = records.len();
                if count > 0 {
                    let saved = match vault.restore_records_batch(&records, Some(now_ts)) {
                        Ok(s) => s,
                        Err(e) => {
                            let err_msg = format!("Lỗi ghi dữ liệu khôi phục vào SQLite: {}", e);
                            if let Ok(mut s) = state.write() {
                                s.is_syncing = false;
                                s.is_restoring = false;
                                s.last_error = Some(err_msg.clone());
                            }
                            return Err(err_msg);
                        }
                    };
                    total_restored += saved;
                    offset += count;
                }
                if !has_more {
                    break;
                }
            }
            Err(e) => {
                if let Ok(mut s) = state.write() {
                    s.is_syncing = false;
                    s.is_restoring = false;
                    s.last_error = Some(e.clone());
                }
                return Err(e);
            }
        }
    }

    if total_restored == 0 {
        let mut legacy_res = check_legacy_user_vault(
            &url,
            &anon_key,
            &access_token,
            Some(Duration::from_secs(15)),
        );

        if let Err(ref e) = legacy_res {
            if e.contains("Token phiên làm việc đã hết hạn") || e.contains("401") {
                if let Some(ref_tok) = &config.refresh_token {
                    if let Ok((new_acc, new_ref)) = refresh_session(&url, &anon_key, ref_tok, Some(Duration::from_secs(15))) {
                        access_token = new_acc.clone();
                        config.access_token = Some(new_acc.clone());
                        config.refresh_token = Some(new_ref.clone());
                        if let Ok(mut s) = state.write() {
                            s.new_tokens = Some((new_acc.clone(), new_ref));
                        }

                        legacy_res = check_legacy_user_vault(
                            &url,
                            &anon_key,
                            &access_token,
                            Some(Duration::from_secs(15)),
                        );
                    }
                }
            }
        }

        match legacy_res {
            Ok(Some(legacy_records)) => {
                if !legacy_records.is_empty() {
                    let saved = match vault.restore_records_batch(&legacy_records, None) {
                        Ok(s) => s,
                        Err(e) => {
                            let err_msg = format!("Lỗi ghi dữ liệu legacy vào SQLite: {}", e);
                            if let Ok(mut s) = state.write() {
                                s.is_syncing = false;
                                s.is_restoring = false;
                                s.last_error = Some(err_msg.clone());
                            }
                            return Err(err_msg);
                        }
                    };
                    total_restored = saved;
                }
            }
            Ok(None) => {}
            Err(e) => {
                if let Ok(mut s) = state.write() {
                    s.is_syncing = false;
                    s.is_restoring = false;
                    s.last_error = Some(e.clone());
                }
                return Err(e);
            }
        }
    }

    if let Ok(mut s) = state.write() {
        s.is_syncing = false;
        s.is_restoring = false;
        s.last_error = None;
        s.retry_in_secs = None;
        s.last_sync_time = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        if let Ok((total, unsynced)) = vault.get_sync_counts() {
            s.total_records_count = total;
            s.pending_records_count = unsynced;
        }
    }

    Ok(total_restored)
}

fn apply_sync_backoff(
    res: &Result<usize, String>,
    current_backoff_secs: &mut Option<u64>,
    next_retry_at: &mut Option<Instant>,
    state: &Arc<RwLock<SyncWorkerState>>,
) {
    match res {
        Ok(_) => {
            *current_backoff_secs = None;
            *next_retry_at = None;
            if let Ok(mut s) = state.write() {
                s.retry_in_secs = None;
            }
        }
        Err(e) if is_retryable_error(e) => {
            let next_secs = current_backoff_secs.map(|s| (s * 2).min(60)).unwrap_or(2);
            *current_backoff_secs = Some(next_secs);
            *next_retry_at = Some(Instant::now() + Duration::from_secs(next_secs));
            if let Ok(mut s) = state.write() {
                s.retry_in_secs = Some(next_secs);
            }
        }
        Err(_) => {
            *current_backoff_secs = None;
            *next_retry_at = None;
            if let Ok(mut s) = state.write() {
                s.retry_in_secs = None;
            }
        }
    }
}

fn run_sync_worker_loop(
    vault: Arc<MailVault>,
    mut config: CloudAuthConfig,
    rx: mpsc::Receiver<SyncCommand>,
    state: Arc<RwLock<SyncWorkerState>>,
) {
    let mut debounce_deadline: Option<Instant> = None;
    let mut next_retry_at: Option<Instant> = None;
    let mut current_backoff_secs: Option<u64> = None;
    let mut last_periodic_sweep = Instant::now();

    loop {
        let now = Instant::now();
        let mut tick_timeout = Duration::from_secs(1);

        if let Some(deadline) = debounce_deadline {
            let rem = deadline.saturating_duration_since(now);
            if rem < tick_timeout {
                tick_timeout = rem.max(Duration::from_millis(10));
            }
        }
        if let Some(retry_at) = next_retry_at {
            let rem = retry_at.saturating_duration_since(now);
            if rem < tick_timeout {
                tick_timeout = rem.max(Duration::from_millis(10));
            }
        }

        match rx.recv_timeout(tick_timeout) {
            Ok(SyncCommand::UpdateConfig(new_cfg)) => {
                if new_cfg.access_token.is_none() && new_cfg.refresh_token.is_none() {
                    next_retry_at = None;
                    current_backoff_secs = None;
                    debounce_deadline = None;
                    if let Ok(mut s) = state.write() {
                        s.last_error = None;
                        s.retry_in_secs = None;
                        s.new_tokens = None;
                        s.last_sync_time = None;
                    }
                }
                config = new_cfg;
            }
            Ok(SyncCommand::Shutdown(ack_tx)) => {
                let retry_allowed = next_retry_at.map(|r| Instant::now() >= r).unwrap_or(true);
                if retry_allowed && config.backup_on_exit && can_sync_credentials(&config) {
                    let _ = perform_delta_sync(&vault, &mut config, &state, Some(Duration::from_secs(1)), false);
                }
                let _ = ack_tx.send(());
                break;
            }
            Ok(SyncCommand::SyncNow(reply_tx)) => {
                debounce_deadline = None;
                current_backoff_secs = None;

                let res = if can_sync_credentials(&config) {
                    perform_delta_sync(&vault, &mut config, &state, Some(Duration::from_secs(15)), true)
                } else {
                    let err = "Chưa đăng nhập tài khoản Cloud".to_string();
                    if let Ok(mut s) = state.write() {
                        s.last_error = Some(err.clone());
                        s.retry_in_secs = None;
                    }
                    Err(err)
                };

                apply_sync_backoff(&res, &mut current_backoff_secs, &mut next_retry_at, &state);

                if let Some(tx) = reply_tx {
                    let _ = tx.send(res);
                }
            }
            Ok(SyncCommand::TriggerDelta) => {
                if config.auto_backup && can_sync_credentials(&config) {
                    debounce_deadline = Some(Instant::now() + Duration::from_secs(5));
                }
            }
            Ok(SyncCommand::Restore(reply_tx)) => {
                debounce_deadline = None;
                next_retry_at = None;
                current_backoff_secs = None;

                let res = perform_restore(&vault, &mut config, &state);
                let _ = reply_tx.send(res);
            }
            Ok(SyncCommand::DeleteRecords(keys)) => {
                if can_sync_credentials(&config) {
                    let (url, anon_key) = config.get_credentials();
                    let user_id = config.user_id.clone().unwrap_or_default();
                    let mut access_token = config.access_token.clone().unwrap_or_default();
                    if let Err(ref e) = delete_report_records_batch(&url, &anon_key, &access_token, &user_id, &keys, Some(Duration::from_secs(15))) {
                        if e.contains("Token phiên làm việc đã hết hạn") || e.contains("401") {
                            if let Some(ref_tok) = &config.refresh_token {
                                if let Ok((new_acc, new_ref)) = refresh_session(&url, &anon_key, ref_tok, Some(Duration::from_secs(15))) {
                                    access_token = new_acc.clone();
                                    config.access_token = Some(new_acc.clone());
                                    config.refresh_token = Some(new_ref.clone());
                                    if let Ok(mut s) = state.write() {
                                        s.new_tokens = Some((new_acc.clone(), new_ref));
                                    }
                                    let _ = delete_report_records_batch(&url, &anon_key, &access_token, &user_id, &keys, Some(Duration::from_secs(15)));
                                }
                            }
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let now = Instant::now();

                // 1. Automatic retry when backoff delay expires
                if let Some(retry_at) = next_retry_at {
                    if now >= retry_at {
                        next_retry_at = None;
                        debounce_deadline = None;

                        if can_sync_credentials(&config) {
                            let (_, unsynced) = vault.get_sync_counts().unwrap_or((0, 0));
                            if unsynced > 0 {
                                let res = perform_delta_sync(&vault, &mut config, &state, Some(Duration::from_secs(15)), true);
                                apply_sync_backoff(&res, &mut current_backoff_secs, &mut next_retry_at, &state);
                            } else {
                                current_backoff_secs = None;
                                if let Ok(mut s) = state.write() {
                                    s.retry_in_secs = None;
                                }
                            }
                        }
                    }
                }

                // 2. Debounced delta sync (preserved if in backoff)
                if let Some(deadline) = debounce_deadline {
                    if now >= deadline {
                        let retry_allowed = next_retry_at.map(|r| now >= r).unwrap_or(true);
                        if retry_allowed {
                            debounce_deadline = None;
                            if config.auto_backup && can_sync_credentials(&config) {
                                let res = perform_delta_sync(&vault, &mut config, &state, Some(Duration::from_secs(15)), true);
                                apply_sync_backoff(&res, &mut current_backoff_secs, &mut next_retry_at, &state);
                            }
                        }
                    }
                }

                // 3. Periodic sweep if auto_backup is true
                if config.auto_backup && can_sync_credentials(&config) {
                    let sweep_interval = Duration::from_secs((config.clamped_interval_minutes() as u64) * 60);
                    if last_periodic_sweep.elapsed() >= sweep_interval {
                        last_periodic_sweep = Instant::now();
                        let retry_allowed = next_retry_at.map(|r| now >= r).unwrap_or(true);
                        if retry_allowed {
                            let res = perform_delta_sync(&vault, &mut config, &state, Some(Duration::from_secs(15)), true);
                            apply_sync_backoff(&res, &mut current_backoff_secs, &mut next_retry_at, &state);
                        }
                    }
                }

                // Periodic count update
                if let Ok((total, unsynced)) = vault.get_sync_counts() {
                    if let Ok(mut s) = state.write() {
                        s.total_records_count = total;
                        s.pending_records_count = unsynced;
                        if let Some(retry_at) = next_retry_at {
                            if now < retry_at {
                                s.retry_in_secs = Some(retry_at.duration_since(now).as_secs() + 1);
                            } else {
                                s.retry_in_secs = None;
                            }
                        } else {
                            s.retry_in_secs = None;
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break;
            }
        }
    }
}
