mod queries;

#[cfg(test)]
mod tests;

use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use serde::{Deserialize, Serialize};
use rusqlite::{params, Connection};

use crate::model::{BattleRecord, FilterMode};
use crate::vault_migrate;

#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;

pub fn extract_receiver_from_raw_bytes(data: &[u8]) -> Option<String> {
    let needle = b"\"receiver\": \"player_";
    if let Some(pos) = data.windows(needle.len()).position(|w| w == needle) {
        let start = pos + needle.len();
        let mut end = start;
        while end < data.len() && data[end] != b'"' {
            end += 1;
        }
        if end > start {
            if let Ok(uid_str) = std::str::from_utf8(&data[start..end]) {
                return Some(uid_str.trim().to_string());
            }
        }
    }
    None
}

pub fn read_file_shared<P: AsRef<Path>>(path: P) -> std::io::Result<Vec<u8>> {
    let p = path.as_ref();
    let mut options = OpenOptions::new();
    options.read(true);

    #[cfg(windows)]
    {
        options.share_mode(7);
    }

    let mut file = options.open(p)?;
    let file_size = file.metadata()?.len();
    if file_size > crate::lilith_stream::MAX_MAIL_FILE_SIZE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "Mail file exceeds max size limit ({} bytes > {} bytes)",
                file_size,
                crate::lilith_stream::MAX_MAIL_FILE_SIZE
            ),
        ));
    }

    let mut buf = Vec::with_capacity(file_size as usize);
    file.by_ref()
        .take(crate::lilith_stream::MAX_MAIL_FILE_SIZE + 1)
        .read_to_end(&mut buf)?;
    if buf.len() as u64 > crate::lilith_stream::MAX_MAIL_FILE_SIZE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Mail file exceeds max size limit",
        ));
    }
    Ok(buf)
}

pub fn get_record_dedup_key(r: &BattleRecord) -> String {
    if !r.mail_id.is_empty() {
        format!("id:{}", r.mail_id)
    } else if !r.filename.is_empty() {
        format!("file:{}", r.filename)
    } else {
        format!(
            "sig:{}:{}:{}:{}:{}",
            r.time_raw, r.battle_type, r.pos_x, r.pos_y, r.damage_pct
        )
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStorageData {
    pub version: u32,
    pub last_updated: String,
    pub total_records: usize,
    pub records: Vec<BattleRecord>,
}

pub struct MailVault {
    db_path: PathBuf,
    binary_dir: PathBuf,
    conn: Mutex<Connection>,
    is_corrupted: bool,
    version: std::sync::atomic::AtomicU64,
}

impl std::fmt::Debug for MailVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailVault")
            .field("db_path", &self.db_path)
            .field("binary_dir", &self.binary_dir)
            .field("is_corrupted", &self.is_corrupted)
            .finish()
    }
}

pub(super) const BATTLE_RECORD_COLUMNS: &str = "\
    mail_id, filename, battle_type, time_raw, time_utc, time_vn, target, target_level, \
    talent_add, pos_x, pos_y, damage_pct, plunder_tier, items_json, item_totals_json, content, \
    account_id, player_name, pvp_combat_type, primary_commander_id, primary_commander_name, \
    secondary_commander_id, secondary_commander_name, target_primary_commander_id, \
    target_primary_commander_name, target_secondary_commander_id, target_secondary_commander_name, \
    primary_is_expertised, secondary_is_expertised, target_primary_is_expertised, \
    target_secondary_is_expertised, target_player_name, kp_gained, kp_lost, dead_dealt, \
    dead_taken, severely_wounded_dealt, severely_wounded_taken, power_lost, raw_header, \
    pvp_troop_key, is_death";

pub(super) fn row_to_battle_record(row: &rusqlite::Row) -> rusqlite::Result<BattleRecord> {
    let mail_id: String = row.get(0)?;
    let filename: String = row.get(1)?;
    let battle_type: String = row.get(2)?;
    let time_raw: i64 = row.get(3)?;
    let time_utc: String = row.get(4)?;
    let time_vn: String = row.get(5)?;
    let target: String = row.get(6)?;
    let target_level: String = row.get(7)?;
    let talent_add: i64 = row.get(8)?;
    let pos_x: i32 = row.get(9)?;
    let pos_y: i32 = row.get(10)?;
    let damage_pct: i32 = row.get(11)?;
    let plunder_tier: i32 = row.get(12)?;
    let items_json: String = row.get(13)?;
    let item_totals_json: String = row.get(14)?;
    let content: String = row.get(15)?;

    let items = if items_json.is_empty() || items_json == "[]" {
        Vec::new()
    } else {
        serde_json::from_str(&items_json).unwrap_or_default()
    };
    let item_totals = if item_totals_json.is_empty() || item_totals_json == "{}" {
        std::collections::HashMap::new()
    } else {
        serde_json::from_str(&item_totals_json).unwrap_or_default()
    };
    let account_id: String = row.get(16).unwrap_or_default();
    let player_name: String = row.get(17).unwrap_or_default();
    let raw_pvp_combat_type: String = row.get(18).unwrap_or_default();
    let pvp_combat_type = if raw_pvp_combat_type == "field" {
        "open-field".to_string()
    } else {
        raw_pvp_combat_type
    };
    let primary_commander_id: u32 = row.get(19).unwrap_or_default();
    let primary_commander_name: String = row.get(20).unwrap_or_default();
    let secondary_commander_id: u32 = row.get(21).unwrap_or_default();
    let secondary_commander_name: String = row.get(22).unwrap_or_default();
    let target_primary_commander_id: u32 = row.get(23).unwrap_or_default();
    let target_primary_commander_name: String = row.get(24).unwrap_or_default();
    let target_secondary_commander_id: u32 = row.get(25).unwrap_or_default();
    let target_secondary_commander_name: String = row.get(26).unwrap_or_default();
    let primary_is_expertised: bool = row.get(27).map(|v: i32| v != 0).unwrap_or(false);
    let secondary_is_expertised: bool = row.get(28).map(|v: i32| v != 0).unwrap_or(false);
    let target_primary_is_expertised: bool = row.get(29).map(|v: i32| v != 0).unwrap_or(false);
    let target_secondary_is_expertised: bool = row.get(30).map(|v: i32| v != 0).unwrap_or(false);
    let target_player_name: String = row.get(31).unwrap_or_default();
    let kp_gained: f64 = row.get(32).unwrap_or_default();
    let kp_lost: f64 = row.get(33).unwrap_or_default();
    let dead_dealt: u64 = row.get(34).unwrap_or_default();
    let dead_taken: u64 = row.get(35).unwrap_or_default();
    let severely_wounded_dealt: u64 = row.get(36).unwrap_or_default();
    let severely_wounded_taken: u64 = row.get(37).unwrap_or_default();
    let power_lost: u64 = row.get(38).unwrap_or_default();
    let raw_header: String = row.get(39).unwrap_or_default();
    let pvp_troop_key: String = row.get(40).unwrap_or_default();
    let is_death: bool = row.get(41).map(|v: i32| v != 0).unwrap_or(false);

    Ok(BattleRecord {
        filename,
        mail_id,
        battle_type,
        time_raw,
        time_utc,
        time_vn,
        target,
        target_level,
        talent_add,
        pos_x,
        pos_y,
        damage_pct,
        plunder_tier,
        items,
        item_totals,
        content,
        account_id,
        player_name,
        pvp_combat_type,
        primary_commander_id,
        primary_commander_name,
        secondary_commander_id,
        secondary_commander_name,
        target_primary_commander_id,
        target_primary_commander_name,
        target_secondary_commander_id,
        target_secondary_commander_name,
        primary_is_expertised,
        secondary_is_expertised,
        target_primary_is_expertised,
        target_secondary_is_expertised,
        target_player_name,
        kp_gained,
        kp_lost,
        dead_dealt,
        dead_taken,
        severely_wounded_dealt,
        severely_wounded_taken,
        power_lost,
        raw_header,
        pvp_troop_key,
        is_death,
    })
}

impl MailVault {
    pub fn new(out_dir: &Path) -> Self {
        let db_path = out_dir.join("rok_history_vault.db");
        let binary_dir = out_dir.join("mail_vault");

        let _ = fs::create_dir_all(out_dir);
        if let Err(e) = fs::create_dir_all(&binary_dir) {
            eprintln!("[-] Không thể tạo thư mục mail_vault: {}", e);
        }

        let (conn, mut is_corrupted) = match Connection::open(&db_path) {
            Ok(c) => (c, false),
            Err(e) => {
                eprintln!("[!] Không thể mở SQLite database {:?}: {}", db_path, e);
                let mem = Connection::open_in_memory().unwrap_or_else(|_| panic!("Failed to open in-memory SQLite"));
                (mem, true)
            }
        };

        if !is_corrupted {
            if let Err(e) = conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;") {
                eprintln!("[!] Cảnh báo WAL mode: {}", e);
            }
            if let Err(e) = vault_migrate::create_schema(&conn) {
                eprintln!("[!] Cảnh báo khởi tạo schema: {}", e);
                let corrupt_path = db_path.with_extension("corrupt");
                let _ = fs::copy(&db_path, &corrupt_path);
                is_corrupted = true;
            }
        }

        let mut vault = Self {
            db_path,
            binary_dir,
            conn: Mutex::new(conn),
            is_corrupted,
            version: std::sync::atomic::AtomicU64::new(1),
        };

        vault.init(out_dir);
        vault
    }

    pub fn version(&self) -> u64 {
        self.version.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn bump_version(&self) {
        self.version.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    pub(super) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn init(&mut self, out_dir: &Path) {
        if self.is_corrupted {
            return;
        }

        let json_path = out_dir.join("rok_history_vault.json");
        if json_path.exists() {
            let count: i64 = {
                let conn = self.conn();
                conn.query_row("SELECT COUNT(*) FROM battle_records", [], |r| r.get(0))
                    .unwrap_or(0)
            };
            if count == 0 {
                let mig_res = {
                    let conn = self.conn();
                    vault_migrate::migrate_from_json(&json_path, &conn)
                };
                match mig_res {
                    Ok(_) => {
                        let migrated_path = out_dir.join("rok_history_vault.json.migrated");
                        let _ = fs::rename(&json_path, &migrated_path);
                    }
                    Err(e) => {
                        eprintln!("[!] Cảnh báo Vault: {}", e);
                        self.is_corrupted = true;
                        return;
                    }
                }
            }
        }

        self.sanitize_records();
    }


    pub fn save_to_disk(&self) -> Result<(), String> {
        if self.is_corrupted {
            return Err(format!(
                "Từ chối ghi đè file vault: file gốc {:?} bị hỏng hoặc lỗi phân tích. Vui lòng kiểm tra bản sao lưu .corrupt",
                self.db_path
            ));
        }
        let conn = self.conn();
        conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);")
            .map_err(|e| format!("WAL checkpoint error: {}", e))
    }

    #[allow(dead_code)]
    pub fn is_corrupted(&self) -> bool {
        self.is_corrupted
    }

    pub fn query_latest_filtered(&self, filter: FilterMode, limit: usize) -> Vec<BattleRecord> {
        let where_clause = match filter {
            FilterMode::AllRewards => "battle_type != 'pvp' AND battle_type != 'fort_combat'",
            FilterMode::AllTargets => "battle_type IN ('motte', 'fort', 'barbarian')",
            FilterMode::AllForts => "battle_type IN ('motte', 'fort')",
            FilterMode::Motte => "battle_type = 'motte'",
            FilterMode::Fort => "battle_type = 'fort'",
            FilterMode::Barbarian => "battle_type = 'barbarian'",
            FilterMode::Gathering => "battle_type = 'gathering'",
            FilterMode::PvP => "battle_type = 'pvp'",
        };
        let sql = format!(
            "SELECT {BATTLE_RECORD_COLUMNS} FROM battle_records WHERE {where_clause} ORDER BY time_raw DESC LIMIT ?1"
        );

        let conn = self.conn();
        let mut stmt = match conn.prepare_cached(&sql) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[!] Lỗi prepare query_latest_filtered: {}", e);
                return Vec::new();
            }
        };

        let rows = match stmt.query_map(params![limit as i64], row_to_battle_record) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[!] Lỗi execute query_latest_filtered: {}", e);
                return Vec::new();
            }
        };

        rows.flatten().collect()
    }

    #[allow(dead_code)]
    pub fn export_vault_json(&self) -> Result<String, String> {
        let records = self.get_records();
        let total_records = records.len();
        let data = VaultStorageData {
            version: 1,
            last_updated: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            total_records,
            records,
        };
        serde_json::to_string_pretty(&data)
            .map_err(|e| format!("Failed to serialize vault JSON: {}", e))
    }

    #[allow(dead_code)]
    pub fn import_records_from_json(&mut self, json: &str) -> Result<usize, String> {
        let clean_json = json.trim_start_matches('\u{feff}');
        let data: VaultStorageData = serde_json::from_str(clean_json)
            .map_err(|e| format!("Failed to parse vault JSON: {}", e))?;
        let count = self.upsert_batch(data.records);
        Ok(count)
    }

    pub fn sanitize_records(&mut self) -> usize {
        struct Cand {
            dedup_key: String,
            mail_id: String,
            target: String,
            content: String,
            target_level: String,
            items_json: String,
            pos_x: i32,
            pos_y: i32,
        }

        let (to_delete, to_update) = {
            let conn = self.conn();
            let mut stmt = match conn.prepare_cached(
                "SELECT dedup_key, mail_id, target, content, target_level, items_json, pos_x, pos_y
                 FROM battle_records
                 WHERE battle_type = 'barbarian'
                   AND (
                     target LIKE '%Pass%'
                     OR content LIKE '%Pass%'
                     OR mail_id IN ('57774831178214367624', '57774881178214367624')
                     OR target_level LIKE '%60%'
                     OR target LIKE '%60%'
                   )"
            ) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[!] Lỗi prepare sanitize_records: {}", e);
                    return 0;
                }
            };

            let rows = match stmt.query_map([], |row| {
                Ok(Cand {
                    dedup_key: row.get(0)?,
                    mail_id: row.get(1)?,
                    target: row.get(2)?,
                    content: row.get(3)?,
                    target_level: row.get(4)?,
                    items_json: row.get(5)?,
                    pos_x: row.get(6)?,
                    pos_y: row.get(7)?,
                })
            }) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("[!] Lỗi query sanitize_records: {}", e);
                    return 0;
                }
            };

            let mut to_delete = Vec::new();
            let mut to_update = Vec::new();

            for r in rows.flatten() {
                if r.target.contains("Pass")
                    || r.content.contains("Pass")
                    || r.mail_id == "57774831178214367624"
                    || r.mail_id == "57774881178214367624"
                {
                    to_delete.push(r.dedup_key);
                    continue;
                }
                let items_empty = r.items_json == "[]" || r.items_json.trim().is_empty();
                if (r.target_level == "60" || r.target == "Dã Man Cấp 60") && items_empty {
                    to_delete.push(r.dedup_key);
                    continue;
                }
                if r.target_level.contains("60") || r.target.contains("60") {
                    let maybe_min_lvl = r.target_level.split_once("-60").map(|(min_str, _)| min_str.trim().to_string())
                        .or_else(|| {
                            if let Some(pos) = r.target.find("-60") {
                                let prefix = &r.target[..pos];
                                prefix.split(|c: char| !c.is_numeric()).rfind(|s| !s.is_empty()).map(|s| s.to_string())
                            } else {
                                None
                            }
                        });
                    if let Some(min_lvl) = maybe_min_lvl {
                        if !min_lvl.is_empty() {
                            let new_target = format!("Dã Man Cấp {}", min_lvl);
                            let new_content = if r.pos_x > 0 && r.pos_y > 0 {
                                format!("{} tại X:{} Y:{}", new_target, r.pos_x, r.pos_y)
                            } else {
                                new_target.clone()
                            };
                            to_update.push((r.dedup_key, new_target, min_lvl, new_content));
                        } else {
                            let new_target = "Dã Man".to_string();
                            let new_target_level = String::new();
                            let new_content = new_target.clone();
                            to_update.push((r.dedup_key, new_target, new_target_level, new_content));
                        }
                    } else if r.target_level == "60" || r.target.contains("Cấp 60") {
                        let new_target = "Dã Man".to_string();
                        let new_target_level = String::new();
                        let new_content = new_target.clone();
                        to_update.push((r.dedup_key, new_target, new_target_level, new_content));
                    }
                }
            }
            (to_delete, to_update)
        };

        let removed = to_delete.len();
        if !to_delete.is_empty() || !to_update.is_empty() {
            let mut conn = self.conn();
            let tx = match conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("[!] Lỗi khởi tạo transaction trong sanitize_records: {}", e);
                    return 0;
                }
            };

            for key in &to_delete {
                if let Err(e) = tx.execute("DELETE FROM battle_records WHERE dedup_key = ?1", params![key]) {
                    eprintln!("[!] Lỗi execute DELETE trong sanitize_records: {}", e);
                }
            }
            for (key, new_tgt, new_lvl, new_cnt) in &to_update {
                if let Err(e) = tx.execute(
                    "UPDATE battle_records SET target = ?1, target_level = ?2, content = ?3 WHERE dedup_key = ?4",
                    params![new_tgt, new_lvl, new_cnt, key],
                ) {
                    eprintln!("[!] Lỗi execute UPDATE trong sanitize_records: {}", e);
                }
            }

            if let Err(e) = tx.commit() {
                eprintln!("[!] Lỗi commit transaction trong sanitize_records: {}", e);
                return 0;
            }
            drop(conn);
            let _ = self.save_to_disk();
        }

        removed
    }

    #[allow(dead_code)]
    pub fn backup_binary_mail(&self, src_path: &Path) -> Result<PathBuf, String> {
        let fname = match src_path.file_name() {
            Some(f) => f.to_string_lossy().to_string(),
            None => return Err("Đường dẫn file không hợp lệ".into()),
        };

        if !fname.starts_with("Persistent.Mail.") {
            return Err("Không phải file Persistent.Mail".into());
        }

        let dst_path = self.binary_dir.join(&fname);

        let bytes = read_file_shared(src_path)
            .map_err(|e| format!("Lỗi đọc file nguồn {}: {}", src_path.display(), e))?;

        if bytes.is_empty() {
            return Err("File rỗng (0 bytes)".into());
        }

        fs::write(&dst_path, &bytes)
            .map_err(|e| format!("Lỗi ghi file sao lưu {}: {}", dst_path.display(), e))?;

        Ok(dst_path)
    }

    pub fn backup_binary_bytes(&self, filename: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        if !filename.starts_with("Persistent.Mail.") {
            return Err("Không phải file Persistent.Mail".into());
        }
        if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
            return Err("Tên file chứa ký tự đường dẫn không hợp lệ".into());
        }
        if bytes.is_empty() {
            return Err("File rỗng (0 bytes)".into());
        }
        if !self.binary_dir.exists() {
            let _ = fs::create_dir_all(&self.binary_dir);
        }
        let dst_path = self.binary_dir.join(filename);
        fs::write(&dst_path, bytes)
            .map_err(|e| format!("Lỗi ghi file sao lưu {}: {}", dst_path.display(), e))?;
        Ok(dst_path)
    }

    pub fn clean_binary_vault(&self) -> Result<(usize, u64), String> {
        if !self.binary_dir.exists() {
            return Ok((0, 0));
        }

        let mut deleted_count = 0;
        let mut bytes_freed = 0;

        let entries = fs::read_dir(&self.binary_dir)
            .map_err(|e| format!("Không thể đọc thư mục mail_vault: {}", e))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
                if fs::remove_file(&path).is_ok() {
                    deleted_count += 1;
                    bytes_freed += len;
                }
            }
        }

        Ok((deleted_count, bytes_freed))
    }
}
