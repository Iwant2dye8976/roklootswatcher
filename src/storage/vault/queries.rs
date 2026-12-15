use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use rusqlite::{params, Connection, OptionalExtension};

use crate::model::BattleRecord;
use super::{
    extract_receiver_from_raw_bytes, get_record_dedup_key, read_file_shared,
    row_to_battle_record, MailVault, BATTLE_RECORD_COLUMNS,
};

pub struct FastSkipIndex {
    known_tokens: HashSet<String>,
    files_with_account: HashSet<String>,
    ignored: HashMap<String, String>,
}

impl FastSkipIndex {
    pub fn should_skip(&self, fname: &str, clean_main_uids: &[&str]) -> bool {
        if !clean_main_uids.is_empty() {
            if let Some(acc_id) = self.ignored.get(fname) {
                let clean_acc = acc_id.strip_prefix("player_").unwrap_or(acc_id).trim();
                if !clean_main_uids.contains(&clean_acc) {
                    return true;
                }
            }
        }
        let id_part = fname.strip_prefix("Persistent.Mail.").unwrap_or(fname);
        let known = self.known_tokens.contains(fname) || self.known_tokens.contains(id_part);
        known && self.files_with_account.contains(fname)
    }
}

impl MailVault {
    pub fn get_vault_file(&self) -> &Path {
        &self.db_path
    }

    pub fn get_binary_dir(&self) -> &Path {
        &self.binary_dir
    }

    pub fn get_records(&self) -> Vec<BattleRecord> {
        let sql = format!("SELECT {BATTLE_RECORD_COLUMNS} FROM battle_records ORDER BY time_raw ASC");
        let conn = self.conn();
        let mut stmt = match conn.prepare_cached(&sql) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[!] Lỗi prepare get_records: {}", e);
                return Vec::new();
            }
        };

        let rows = match stmt.query_map([], row_to_battle_record) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[!] Lỗi query get_records: {}", e);
                return Vec::new();
            }
        };

        rows.flatten().collect()
    }

    pub fn total_count(&self) -> usize {
        let conn = self.conn();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM battle_records", [], |r| r.get(0))
            .unwrap_or(0);
        count as usize
    }

    pub fn contains_file_or_id(&self, fname: &str) -> bool {
        let id_part = fname.strip_prefix("Persistent.Mail.").unwrap_or(fname);
        let p1 = fname;
        let p2 = format!("file:{}", fname);
        let p3 = format!("id:{}", id_part);
        let p4 = format!("id:{}", fname);

        let conn = self.conn();
        let mut stmt = match conn.prepare_cached(
            "SELECT 1 FROM battle_records WHERE dedup_key = ?1 OR dedup_key = ?2 OR dedup_key = ?3 OR dedup_key = ?4 LIMIT 1"
        ) {
            Ok(s) => s,
            Err(_) => return false,
        };

        stmt.exists(params![p1, p2, p3, p4]).unwrap_or(false)
    }

    pub fn record_has_account_id(&self, fname: &str) -> bool {
        let conn = self.conn();
        conn.query_row(
            "SELECT 1 FROM battle_records WHERE (filename = ?1 OR mail_id = ?1) AND account_id IS NOT NULL AND account_id != '' LIMIT 1",
            params![fname],
            |_| Ok(()),
        )
        .is_ok()
    }

    pub fn load_fast_skip_index(&self) -> FastSkipIndex {
        let conn = self.conn();
        let mut known_tokens = HashSet::new();
        let mut files_with_account = HashSet::new();
        if let Ok(mut stmt) = conn.prepare_cached(
            "SELECT dedup_key, filename, mail_id, account_id FROM battle_records",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3).unwrap_or_default(),
                ))
            }) {
                for (dedup_key, filename, mail_id, account_id) in rows.flatten() {
                    if let Some(stripped) = dedup_key.strip_prefix("file:") {
                        known_tokens.insert(stripped.to_string());
                    } else if let Some(stripped) = dedup_key.strip_prefix("id:") {
                        known_tokens.insert(stripped.to_string());
                    }
                    known_tokens.insert(dedup_key);
                    if !account_id.is_empty() {
                        if !filename.is_empty() {
                            files_with_account.insert(filename);
                        }
                        if !mail_id.is_empty() {
                            files_with_account.insert(mail_id);
                        }
                    }
                }
            }
        }

        let mut ignored = HashMap::new();
        if let Ok(mut stmt) = conn.prepare_cached("SELECT filename, account_id FROM ignored_mail_files") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                for (fname, acc_id) in rows.flatten() {
                    ignored.insert(fname, acc_id);
                }
            }
        }

        FastSkipIndex {
            known_tokens,
            files_with_account,
            ignored,
        }
    }

    pub fn is_file_ignored(&self, fname: &str, main_uids: &[String]) -> bool {
        let conn = self.conn();
        let acc: Option<String> = conn
            .query_row(
                "SELECT account_id FROM ignored_mail_files WHERE filename = ?1 LIMIT 1",
                params![fname],
                |r| r.get(0),
            )
            .ok();

        if let Some(acc_id) = acc {
            let clean_acc = acc_id.strip_prefix("player_").unwrap_or(&acc_id).trim();
            !main_uids.iter().any(|u| {
                let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                clean_u == clean_acc
            })
        } else {
            false
        }
    }

    pub fn mark_files_ignored(&self, files: &[(String, String)]) {
        if files.is_empty() {
            return;
        }
        let mut conn = self.conn();
        if let Ok(tx) = conn.transaction() {
            if let Ok(mut stmt) = tx.prepare_cached(
                "INSERT OR REPLACE INTO ignored_mail_files (filename, account_id) VALUES (?1, ?2)",
            ) {
                for (fname, acc_id) in files {
                    let _ = stmt.execute(params![fname, acc_id]);
                }
            }
            let _ = tx.commit();
        };
    }

    pub fn clear_ignored_files(&self) {
        let conn = self.conn();
        let _ = conn.execute("DELETE FROM ignored_mail_files", []);
    }

    pub fn backfill_missing_account_ids(&mut self, _out_dir: &Path) -> usize {
        let empty_records: Vec<(String, String, String)> = {
            let conn = self.conn();
            let mut stmt = match conn.prepare(
                "SELECT dedup_key, filename, mail_id FROM battle_records WHERE account_id IS NULL OR account_id = ''"
            ) {
                Ok(s) => s,
                Err(_) => return 0,
            };
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            });
            match rows {
                Ok(r) => r.flatten().collect(),
                Err(_) => Vec::new(),
            }
        };

        if empty_records.is_empty() {
            return 0;
        }

        let default_mail_dir = PathBuf::from(r"C:\Program Files (x86)\Rise of Kingdoms\Rise of Kingdoms Game\save\mailcache");
        let mut bin_map: HashMap<String, PathBuf> = HashMap::new();
        for d in [&self.binary_dir, &default_mail_dir] {
            if let Ok(entries) = fs::read_dir(d) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                            bin_map.entry(name.to_string()).or_insert(p);
                        }
                    }
                }
            }
        }

        let mut updates: Vec<(String, String)> = Vec::new();

        for (dedup_key, filename, mail_id) in empty_records {
            let mut found_account: Option<String> = None;

            let mut bin_keys = vec![filename.clone()];
            if !mail_id.is_empty() {
                bin_keys.push(format!("Persistent.Mail.{}", mail_id));
            }

            for key in bin_keys {
                if let Some(cand) = bin_map.get(&key) {
                    if let Ok(bytes) = read_file_shared(cand) {
                        if let Some(uid) = extract_receiver_from_raw_bytes(&bytes) {
                            found_account = Some(uid);
                            break;
                        }
                    }
                }
            }

            if let Some(uid) = found_account {
                updates.push((dedup_key, uid));
            }
        }

        if updates.is_empty() {
            return 0;
        }

        let updated_count = updates.len();
        let mut conn = self.conn();
        if let Ok(tx) = conn.transaction() {
            if let Ok(mut stmt) = tx.prepare_cached("UPDATE battle_records SET account_id = ?1 WHERE dedup_key = ?2") {
                for (dedup_key, uid) in updates {
                    let _ = stmt.execute(params![uid, dedup_key]);
                }
            }
            let _ = tx.commit();
        }

        updated_count
    }

    pub fn count_records_except_uids(&self, main_uids: &[String]) -> usize {
        if main_uids.is_empty() {
            return 0;
        }
        let clean_uids: Vec<String> = main_uids
            .iter()
            .map(|u| u.strip_prefix("player_").unwrap_or(u).trim().to_string())
            .filter(|u| !u.is_empty())
            .collect();
        if clean_uids.is_empty() {
            return 0;
        }

        let conn = self.conn();
        let placeholders: Vec<String> = (1..=clean_uids.len()).map(|i| format!("?{}", i)).collect();
        let sql = format!(
            "SELECT COUNT(*) FROM battle_records WHERE REPLACE(COALESCE(account_id, ''), 'player_', '') NOT IN ({})",
            placeholders.join(", ")
        );
        let params: Vec<&dyn rusqlite::ToSql> = clean_uids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        conn.query_row(&sql, rusqlite::params_from_iter(params), |r| r.get::<_, usize>(0)).unwrap_or(0)
    }

    pub fn delete_records_except_uids(&mut self, main_uids: &[String]) -> (usize, Vec<String>) {
        if main_uids.is_empty() {
            return (0, Vec::new());
        }
        let clean_uids: Vec<String> = main_uids
            .iter()
            .map(|u| u.strip_prefix("player_").unwrap_or(u).trim().to_string())
            .filter(|u| !u.is_empty())
            .collect();
        if clean_uids.is_empty() {
            return (0, Vec::new());
        }

        let mut conn = self.conn();
        let placeholders: Vec<String> = (1..=clean_uids.len()).map(|i| format!("?{}", i)).collect();
        let select_files_sql = format!(
            "SELECT filename, dedup_key FROM battle_records WHERE REPLACE(COALESCE(account_id, ''), 'player_', '') NOT IN ({})",
            placeholders.join(", ")
        );
        let params: Vec<&dyn rusqlite::ToSql> = clean_uids.iter().map(|s| s as &dyn rusqlite::ToSql).collect();

        // 1. Collect all filenames and dedup_keys of non-main records to delete from disk caches
        let (files_to_delete, keys_to_delete): (Vec<String>, Vec<String>) = {
            if let Ok(mut stmt) = conn.prepare(&select_files_sql) {
                if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(params.iter().copied()), |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                }) {
                    rows.flatten().unzip()
                } else {
                    (Vec::new(), Vec::new())
                }
            } else {
                (Vec::new(), Vec::new())
            }
        };

        // 2. Perform deletion inside an immediate transaction
        let delete_sql = format!(
            "DELETE FROM battle_records WHERE REPLACE(COALESCE(account_id, ''), 'player_', '') NOT IN ({})",
            placeholders.join(", ")
        );

        let deleted = {
            if let Ok(tx) = conn.transaction() {
                let n = tx.execute(&delete_sql, rusqlite::params_from_iter(params)).unwrap_or(0);
                let _ = tx.commit();
                n
            } else {
                0
            }
        };

        if deleted == 0 {
            return (0, Vec::new());
        }

        self.bump_version();

        // 3. Remove raw binary files from mail_vault
        for fname in &files_to_delete {
            if fname.contains('/') || fname.contains('\\') || fname.contains("..") {
                continue;
            }
            let p = self.binary_dir.join(fname);
            if p.is_file() {
                let _ = fs::remove_file(p);
            }
        }

        // 4. Force WAL checkpoint to flush to disk
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

        (deleted, keys_to_delete)
    }

    fn upsert_inner(conn: &Connection, rec: BattleRecord) -> bool {
        let dedup_key = get_record_dedup_key(&rec);

        let existing: Option<BattleRecord> = {
            let sql = format!("SELECT {BATTLE_RECORD_COLUMNS} FROM battle_records WHERE dedup_key = ?1");
            let mut select_stmt = match conn.prepare_cached(&sql) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[!] Lỗi prepare select for upsert: {}", e);
                    return false;
                }
            };

            select_stmt
                .query_row(params![&dedup_key], row_to_battle_record)
                .optional()
                .unwrap_or(None)
        };

        if let Some(mut existing) = existing {
            let mut modified = false;
            if rec.battle_type != "other" && (existing.battle_type == "other" || existing.battle_type.is_empty()) {
                existing.battle_type = rec.battle_type;
                modified = true;
            }
            if !rec.items.is_empty()
                && (existing.items.is_empty()
                    || existing.items != rec.items
                    || existing.item_totals != rec.item_totals)
            {
                existing.items = rec.items;
                existing.item_totals = rec.item_totals;
                modified = true;
            }
            if rec.damage_pct > 0 && existing.damage_pct == 0 {
                existing.damage_pct = rec.damage_pct;
                modified = true;
            }
            if rec.plunder_tier > 0 && existing.plunder_tier == 0 {
                existing.plunder_tier = rec.plunder_tier;
                modified = true;
            }
            if !rec.target.is_empty() && existing.target.is_empty() {
                existing.target = rec.target;
                modified = true;
            }
            if !rec.content.is_empty() && existing.content.is_empty() {
                existing.content = rec.content;
                modified = true;
            }
            if rec.pos_x != 0 && existing.pos_x == 0 {
                existing.pos_x = rec.pos_x;
                existing.pos_y = rec.pos_y;
                modified = true;
            }
            if !rec.time_vn.is_empty() && existing.time_vn.is_empty() {
                existing.time_vn = rec.time_vn;
                modified = true;
            }
            if rec.time_raw > 0 && existing.time_raw == 0 {
                existing.time_raw = rec.time_raw;
                modified = true;
            }
            if !rec.account_id.is_empty() && existing.account_id != rec.account_id {
                existing.account_id = rec.account_id;
                modified = true;
            }
            if !rec.player_name.is_empty() && existing.player_name != rec.player_name {
                existing.player_name = rec.player_name;
                modified = true;
            }
            if !rec.raw_header.is_empty() && existing.raw_header.is_empty() {
                existing.raw_header = rec.raw_header;
                modified = true;
            }
            if !rec.pvp_troop_key.is_empty() && existing.pvp_troop_key.is_empty() {
                existing.pvp_troop_key = rec.pvp_troop_key;
                existing.is_death = rec.is_death;
                modified = true;
            }

            if modified {
                let items_json = serde_json::to_string(&existing.items).unwrap_or_else(|_| "[]".to_string());
                let item_totals_json = serde_json::to_string(&existing.item_totals).unwrap_or_else(|_| "{}".to_string());

                let mut update_stmt = match conn.prepare_cached(
                    "UPDATE battle_records SET
                        battle_type = ?1,
                        damage_pct = ?2,
                        plunder_tier = ?3,
                        target = ?4,
                        content = ?5,
                        pos_x = ?6,
                        pos_y = ?7,
                        time_vn = ?8,
                        time_raw = ?9,
                        items_json = ?10,
                        item_totals_json = ?11,
                        account_id = ?12,
                        player_name = ?13,
                        raw_header = ?14,
                        pvp_troop_key = ?15,
                        is_death = ?16,
                        synced_at = NULL
                    WHERE dedup_key = ?17"
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[!] Lỗi prepare update for upsert: {}", e);
                        return false;
                    }
                };

                if let Err(e) = update_stmt.execute(params![
                    existing.battle_type,
                    existing.damage_pct,
                    existing.plunder_tier,
                    existing.target,
                    existing.content,
                    existing.pos_x,
                    existing.pos_y,
                    existing.time_vn,
                    existing.time_raw,
                    items_json,
                    item_totals_json,
                    existing.account_id,
                    existing.player_name,
                    existing.raw_header,
                    existing.pvp_troop_key,
                    existing.is_death as i32,
                    dedup_key,
                ]) {
                    eprintln!("[!] Lỗi execute update for upsert: {}", e);
                    false
                } else {
                    true
                }
            } else {
                false
            }
        } else {
            let items_json = serde_json::to_string(&rec.items).unwrap_or_else(|_| "[]".to_string());
            let item_totals_json = serde_json::to_string(&rec.item_totals).unwrap_or_else(|_| "{}".to_string());

            let mut insert_stmt = match conn.prepare_cached(
                "INSERT INTO battle_records (
                    mail_id, filename, battle_type, time_raw, time_utc, time_vn,
                    target, target_level, talent_add, pos_x, pos_y, damage_pct,
                    plunder_tier, items_json, item_totals_json, content, dedup_key, synced_at,
                    account_id, player_name,
                    pvp_combat_type, primary_commander_id, primary_commander_name,
                    secondary_commander_id, secondary_commander_name,
                    target_primary_commander_id, target_primary_commander_name,
                    target_secondary_commander_id, target_secondary_commander_name,
                    primary_is_expertised, secondary_is_expertised,
                    target_primary_is_expertised, target_secondary_is_expertised,
                    target_player_name,
                    kp_gained, kp_lost, dead_dealt, dead_taken,
                    severely_wounded_dealt, severely_wounded_taken,
                    raw_header, pvp_troop_key, is_death, power_lost
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, NULL, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41, ?42, ?43)"
            ) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[!] Lỗi prepare insert for upsert: {}", e);
                    return false;
                }
            };

            match insert_stmt.execute(params![
                rec.mail_id,
                rec.filename,
                rec.battle_type,
                rec.time_raw,
                rec.time_utc,
                rec.time_vn,
                rec.target,
                rec.target_level,
                rec.talent_add,
                rec.pos_x,
                rec.pos_y,
                rec.damage_pct,
                rec.plunder_tier,
                items_json,
                item_totals_json,
                rec.content,
                dedup_key,
                rec.account_id,
                rec.player_name,
                rec.pvp_combat_type,
                rec.primary_commander_id,
                rec.primary_commander_name,
                rec.secondary_commander_id,
                rec.secondary_commander_name,
                rec.target_primary_commander_id,
                rec.target_primary_commander_name,
                rec.target_secondary_commander_id,
                rec.target_secondary_commander_name,
                rec.primary_is_expertised as i32,
                rec.secondary_is_expertised as i32,
                rec.target_primary_is_expertised as i32,
                rec.target_secondary_is_expertised as i32,
                rec.target_player_name,
                rec.kp_gained,
                rec.kp_lost,
                rec.dead_dealt,
                rec.dead_taken,
                rec.severely_wounded_dealt,
                rec.severely_wounded_taken,
                rec.raw_header,
                rec.pvp_troop_key,
                rec.is_death as i32,
                rec.power_lost,
            ]) {
                Ok(_) => true,
                Err(e) => {
                    eprintln!("[!] Lỗi execute insert for upsert: {}", e);
                    false
                }
            }
        }
    }

    pub fn upsert(&mut self, rec: BattleRecord) -> bool {
        let conn = self.conn();
        let is_new = Self::upsert_inner(&conn, rec);
        if is_new {
            self.bump_version();
        }
        is_new
    }

    pub fn upsert_batch(&mut self, recs: Vec<BattleRecord>) -> usize {
        if recs.is_empty() {
            return 0;
        }
        let mut conn = self.conn();
        let tx = match conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("[!] Lỗi khởi tạo transaction trong upsert_batch: {}", e);
                return 0;
            }
        };

        let mut new_count = 0;
        for r in recs {
            if Self::upsert_inner(&tx, r) {
                new_count += 1;
            }
        }

        if let Err(e) = tx.commit() {
            eprintln!("[!] Lỗi commit transaction trong upsert_batch: {}", e);
            return 0;
        }
        drop(conn);

        if new_count > 0 {
            self.bump_version();
            let _ = self.save_to_disk();
        }
        new_count
    }

    pub fn get_unsynced_records(&self, limit: usize) -> rusqlite::Result<Vec<(String, BattleRecord)>> {
        let sql = format!(
            "SELECT {BATTLE_RECORD_COLUMNS}, dedup_key FROM battle_records WHERE synced_at IS NULL ORDER BY time_raw ASC LIMIT ?1"
        );
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let rec = row_to_battle_record(row)?;
            let dedup_key: String = row.get(42)?;
            Ok((dedup_key, rec))
        })?;
        rows.collect()
    }

    pub fn mark_records_synced(&self, dedup_keys: &[String], timestamp: i64) -> rusqlite::Result<usize> {
        if dedup_keys.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut updated = 0;
        {
            let mut stmt = tx.prepare_cached(
                "UPDATE battle_records SET synced_at = ?1 WHERE dedup_key = ?2"
            )?;
            for key in dedup_keys {
                updated += stmt.execute(params![timestamp, key])?;
            }
        }
        tx.commit()?;
        Ok(updated)
    }

    pub fn get_sync_counts(&self) -> rusqlite::Result<(usize, usize)> {
        let conn = self.conn();
        let total: i64 = conn
            .prepare_cached("SELECT COUNT(*) FROM battle_records")?
            .query_row([], |row| row.get(0))?;
        let unsynced: i64 = conn
            .prepare_cached("SELECT COUNT(*) FROM battle_records WHERE synced_at IS NULL")?
            .query_row([], |row| row.get(0))?;
        Ok((total as usize, unsynced as usize))
    }

    pub fn get_cloud_user_id(&self) -> rusqlite::Result<Option<String>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT value FROM vault_meta WHERE key = 'synced_user_id'"
        )?;
        match stmt.query_row([], |row| row.get::<_, String>(0)) {
            Ok(val) => Ok(Some(val)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn set_cloud_user_id(&self, user_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn();
        conn.execute(
            "INSERT OR REPLACE INTO vault_meta (key, value) VALUES ('synced_user_id', ?1)",
            params![user_id],
        )?;
        Ok(())
    }

    pub fn restore_records_batch(&self, recs: &[BattleRecord], timestamp: Option<i64>) -> rusqlite::Result<usize> {
        if recs.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut restored = 0;
        {
            let mut insert_stmt = tx.prepare_cached(
                "INSERT INTO battle_records (
                    mail_id, filename, battle_type, time_raw, time_utc, time_vn,
                    target, target_level, talent_add, pos_x, pos_y, damage_pct,
                    plunder_tier, items_json, item_totals_json, content, dedup_key, synced_at,
                    account_id, player_name,
                    pvp_combat_type, primary_commander_id, primary_commander_name,
                    secondary_commander_id, secondary_commander_name,
                    target_primary_commander_id, target_primary_commander_name,
                    target_secondary_commander_id, target_secondary_commander_name,
                    primary_is_expertised, secondary_is_expertised,
                    target_primary_is_expertised, target_secondary_is_expertised,
                    target_player_name,
                    kp_gained, kp_lost, dead_dealt, dead_taken,
                    severely_wounded_dealt, severely_wounded_taken, power_lost
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41)
                ON CONFLICT(dedup_key) DO UPDATE SET
                    synced_at = COALESCE(battle_records.synced_at, excluded.synced_at),
                    account_id = CASE WHEN battle_records.account_id IS NULL OR battle_records.account_id = '' THEN excluded.account_id ELSE battle_records.account_id END,
                    player_name = CASE WHEN battle_records.player_name IS NULL OR battle_records.player_name = '' THEN excluded.player_name ELSE battle_records.player_name END"
            )?;
            for r in recs {
                let dedup_key = get_record_dedup_key(r);
                let items_json = serde_json::to_string(&r.items).unwrap_or_else(|_| "[]".to_string());
                let item_totals_json = serde_json::to_string(&r.item_totals).unwrap_or_else(|_| "{}".to_string());
                let changed = insert_stmt.execute(params![
                    r.mail_id,
                    r.filename,
                    r.battle_type,
                    r.time_raw,
                    r.time_utc,
                    r.time_vn,
                    r.target,
                    r.target_level,
                    r.talent_add,
                    r.pos_x,
                    r.pos_y,
                    r.damage_pct,
                    r.plunder_tier,
                    items_json,
                    item_totals_json,
                    r.content,
                    dedup_key,
                    timestamp,
                    r.account_id,
                    r.player_name,
                    r.pvp_combat_type,
                    r.primary_commander_id,
                    r.primary_commander_name,
                    r.secondary_commander_id,
                    r.secondary_commander_name,
                    r.target_primary_commander_id,
                    r.target_primary_commander_name,
                    r.target_secondary_commander_id,
                    r.target_secondary_commander_name,
                    r.primary_is_expertised as i32,
                    r.secondary_is_expertised as i32,
                    r.target_primary_is_expertised as i32,
                    r.target_secondary_is_expertised as i32,
                    r.target_player_name,
                    r.kp_gained,
                    r.kp_lost,
                    r.dead_dealt,
                    r.dead_taken,
                    r.severely_wounded_dealt,
                    r.severely_wounded_taken,
                    r.power_lost,
                ])?;
                if changed > 0 {
                    restored += 1;
                }
            }
        }
        tx.commit()?;
        drop(conn);
        if restored > 0 {
            self.bump_version();
        }
        let _ = self.save_to_disk();
        Ok(restored)
    }
}
