use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use chrono::NaiveDate;

use crate::analyzer::{filter_records_by_date, generate_statistics};
use crate::model::{AppLanguage, BattleRecord, FilterMode};
use super::{RoKMailWatcher, WatcherUiEvent};

impl RoKMailWatcher {
    pub fn set_filter_state_all(
        &self,
        mode: FilterMode,
        account: Option<String>,
        start_date: Option<NaiveDate>,
        end_date: Option<NaiveDate>,
        days: Option<u32>,
    ) {
        *self.mode.write().unwrap_or_else(|e| e.into_inner()) = mode;
        *self.selected_account.write().unwrap_or_else(|e| e.into_inner()) = account;
        *self.start_date.write().unwrap_or_else(|e| e.into_inner()) = start_date;
        *self.end_date.write().unwrap_or_else(|e| e.into_inner()) = end_date;
        *self.days.write().unwrap_or_else(|e| e.into_inner()) = days;
        self.recompute_filtered_records_and_stats();
    }

    pub fn recompute_filtered_records_and_stats(&self) -> (usize, usize) {
        let all = self.get_or_load_all_records();
        let mode = self.get_mode();
        let sel_acc = self.selected_account.read().unwrap_or_else(|e| e.into_inner()).clone();
        let main_uids = self.main_account_uids.read().unwrap_or_else(|e| e.into_inner()).clone();
        let ignore_non_main = self.get_ignore_non_main_reports();

        let s = *self.start_date.read().unwrap_or_else(|e| e.into_inner());
        let e = *self.end_date.read().unwrap_or_else(|e| e.into_inner());
        let d = *self.days.read().unwrap_or_else(|e| e.into_inner());
        let is_unfiltered = s.is_none() && e.is_none() && d.is_none();

        let clean_sel_acc = sel_acc.as_deref().map(|acc| {
            acc.strip_prefix("player_").unwrap_or(acc).trim().to_string()
        });
        let clean_main_uids: std::collections::HashSet<String> = if ignore_non_main && !main_uids.is_empty() {
            main_uids.iter().map(|u| u.strip_prefix("player_").unwrap_or(u).trim().to_string()).collect()
        } else {
            std::collections::HashSet::new()
        };

        // Fast path: if no filters at all, avoid cloning BattleRecords
        if mode == FilterMode::AllRewards
            && clean_sel_acc.is_none()
            && (!ignore_non_main || clean_main_uids.is_empty())
            && is_unfiltered
        {
            let count = all.len();
            let new_stats = generate_statistics(&all);
            *self.active_records.write().unwrap_or_else(|e| e.into_inner()) = Arc::clone(&all);
            *self.stats.write().unwrap_or_else(|e| e.into_inner()) = new_stats.clone();
            let _ = self.ui_sender.send(WatcherUiEvent::StatsUpdated {
                stats: new_stats,
                active_count: count,
            });
            return (count, count);
        }

        let matches_acc = |r: &BattleRecord| {
            let clean_rec = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
            if ignore_non_main
                && !clean_main_uids.is_empty()
                && (clean_rec.is_empty() || !clean_main_uids.contains(clean_rec))
            {
                return false;
            }
            match &clean_sel_acc {
                Some(acc) => !acc.is_empty() && clean_rec == acc.as_str(),
                None => true,
            }
        };

        let (active_arc, total_mode_count) = if is_unfiltered {
            let active_vec: Vec<BattleRecord> = all
                .iter()
                .filter(|r| mode.matches(&r.battle_type) && matches_acc(r))
                .cloned()
                .collect();
            let cnt = active_vec.len();
            (Arc::new(active_vec), cnt)
        } else {
            let total_cnt = all
                .iter()
                .filter(|r| mode.matches(&r.battle_type) && matches_acc(r))
                .count();
            let active_vec = filter_records_by_date(
                all.iter().filter(|r| mode.matches(&r.battle_type) && matches_acc(r)),
                s,
                e,
                d,
            );
            (Arc::new(active_vec), total_cnt)
        };

        let active_cnt = active_arc.len();
        let new_stats = generate_statistics(&active_arc);

        *self.active_records.write().unwrap_or_else(|e| e.into_inner()) = Arc::clone(&active_arc);
        *self.stats.write().unwrap_or_else(|e| e.into_inner()) = new_stats.clone();

        let _ = self.ui_sender.send(WatcherUiEvent::StatsUpdated {
            stats: new_stats,
            active_count: active_cnt,
        });

        (total_mode_count, active_cnt)
    }

    pub fn set_mode(&self, new_mode: FilterMode) {
        *self.mode.write().unwrap_or_else(|e| e.into_inner()) = new_mode;
        let lang = self.get_language();
        let mode_lbl = new_mode.label(lang);
        let msg1 = match lang {
            AppLanguage::Vietnamese => format!("Đã chuyển chế độ mục tiêu: {}", mode_lbl),
            AppLanguage::English => format!("Switched target filter mode: {}", mode_lbl),
        };
        self.log("INFO", &msg1);
        let (total_mode, active_cnt) = self.recompute_filtered_records_and_stats();
        let msg2 = match lang {
            AppLanguage::Vietnamese => format!(
                "Bộ lọc cập nhật tức thì: Tìm thấy {} trận ({} trận khớp ngày).",
                total_mode, active_cnt
            ),
            AppLanguage::English => format!(
                "Filter updated immediately: Found {} records ({} matching date).",
                total_mode, active_cnt
            ),
        };
        self.log("SUCCESS", &msg2);
    }

    pub fn set_account_filter(&self, account: Option<String>) {
        *self.selected_account.write().unwrap_or_else(|e| e.into_inner()) = account;
        let (total_mode, active_cnt) = self.recompute_filtered_records_and_stats();
        let lang = self.get_language();
        let msg = match lang {
            AppLanguage::Vietnamese => format!("Lọc tài khoản: Tìm thấy {} trận ({} trận khớp ngày).", total_mode, active_cnt),
            AppLanguage::English => format!("Account filter: Found {} records ({} matching date).", total_mode, active_cnt),
        };
        self.log("INFO", &msg);
    }

    pub fn get_selected_account(&self) -> Option<String> {
        self.selected_account.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get_main_account_uids(&self) -> Vec<String> {
        self.main_account_uids.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_main_account_uids(&self, uids: Vec<String>) {
        *self.main_account_uids.write().unwrap_or_else(|e| e.into_inner()) = uids;
        self.vault.read().unwrap_or_else(|e| e.into_inner()).clear_ignored_files();
        self.recompute_filtered_records_and_stats();
    }

    pub fn get_ignore_non_main_reports(&self) -> bool {
        self.ignore_non_main_reports.load(Ordering::SeqCst)
    }

    pub fn set_ignore_non_main_reports(&self, enabled: bool) {
        self.ignore_non_main_reports.store(enabled, Ordering::SeqCst);
        self.vault.read().unwrap_or_else(|e| e.into_inner()).clear_ignored_files();
        self.recompute_filtered_records_and_stats();
    }

    pub fn count_non_main_records(&self) -> usize {
        if self.get_ignore_non_main_reports() {
            return 0;
        }
        let main_uids = self.get_main_account_uids();
        if main_uids.is_empty() {
            return 0;
        }
        let v = self.vault.read().unwrap_or_else(|e| e.into_inner());
        v.count_records_except_uids(&main_uids)
    }

    pub fn delete_non_main_records(&self) -> usize {
        let main_uids = self.get_main_account_uids();
        if main_uids.is_empty() {
            return 0;
        }
        let (deleted, keys) = {
            let mut v = self.vault.write().unwrap_or_else(|e| e.into_inner());
            v.delete_records_except_uids(&main_uids)
        };
        if deleted > 0 {
            self.invalidate_records_cache();
            self.recompute_filtered_records_and_stats();
            if !keys.is_empty() {
                self.send_sync_command(crate::cloud_sync::SyncCommand::DeleteRecords(keys));
            }
            self.notify_sync_trigger();
        }
        deleted
    }

    pub fn get_all_detected_accounts(&self) -> Vec<(String, String)> {
        let all = self.get_or_load_all_records();
        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();
        let mut map: HashMap<String, String> = HashMap::new();
        for r in all.iter() {
            let clean_acc = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
            if ignore_non_main && !main_uids.is_empty() {
                let is_main = !clean_acc.is_empty() && main_uids.iter().any(|u| {
                    let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                    clean_u == clean_acc
                });
                if !is_main {
                    continue;
                }
            }
            if !clean_acc.is_empty() {
                let entry = map.entry(clean_acc.to_string()).or_default();
                if entry.is_empty() && !r.player_name.is_empty() {
                    *entry = r.player_name.clone();
                }
            }
        }
        let mut list: Vec<(String, String)> = map
            .into_iter()
            .map(|(acc_id, p_name)| {
                let label = if !p_name.is_empty() {
                    format!("{} ({})", p_name, acc_id)
                } else {
                    format!("UID: {}", acc_id)
                };
                (acc_id, label)
            })
            .collect();
        list.sort_by(|a, b| a.1.cmp(&b.1));
        list
    }

    pub fn get_accounts(&self) -> Vec<(String, String)> {
        let all_detected = self.get_all_detected_accounts();
        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();
        if !ignore_non_main || main_uids.is_empty() {
            return all_detected;
        }
        all_detected
            .into_iter()
            .filter(|(acc_id, _)| {
                let clean_acc = acc_id.strip_prefix("player_").unwrap_or(acc_id).trim();
                main_uids.iter().any(|u| {
                    let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                    clean_u == clean_acc
                })
            })
            .collect()
    }

    pub fn get_active_records(&self) -> Arc<Vec<BattleRecord>> {
        Arc::clone(&*self.active_records.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn with_vault_records<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&[BattleRecord]) -> R,
    {
        let recs = self.get_or_load_all_records();
        f(&recs)
    }

    pub fn get_latest_vault_records(&self, filter: FilterMode, limit: usize) -> Vec<BattleRecord> {
        let v = self.vault.read().unwrap_or_else(|e| e.into_inner());
        v.query_latest_filtered(filter, limit)
    }

    pub fn get_today_vault_records(&self, filter: FilterMode) -> Vec<BattleRecord> {
        let all = self.get_or_load_all_records();
        let today = crate::analyzer::current_date_vn();
        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();

        let filtered_by_date = crate::analyzer::filter_records_by_date(
            all.as_slice(),
            Some(today),
            Some(today),
            None,
        );

        filtered_by_date
            .into_iter()
            .filter(|r| {
                if ignore_non_main && !main_uids.is_empty() {
                    let clean_rec = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                    let is_main = !clean_rec.is_empty() && main_uids.iter().any(|u| {
                        let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                        clean_u == clean_rec
                    });
                    if !is_main {
                        return false;
                    }
                }

                match filter {
                    FilterMode::AllRewards => r.battle_type != "pvp" && r.battle_type != "fort_combat",
                    FilterMode::AllTargets => !matches!(r.battle_type.as_str(), "gathering" | "pvp" | "fort_combat"),
                    FilterMode::Fort => r.battle_type == "fort",
                    FilterMode::Motte => r.battle_type == "motte",
                    FilterMode::Barbarian => r.battle_type == "barbarian",
                    FilterMode::Gathering => r.battle_type == "gathering",
                    FilterMode::AllForts => matches!(r.battle_type.as_str(), "motte" | "fort"),
                    FilterMode::PvP => r.battle_type == "pvp",
                }
            })
            .collect()
    }

    pub fn is_single_day_filter(&self) -> bool {
        let s = *self.start_date.read().unwrap_or_else(|e| e.into_inner());
        let e_date = *self.end_date.read().unwrap_or_else(|e| e.into_inner());
        let d = *self.days.read().unwrap_or_else(|e| e.into_inner());
        if d == Some(1) {
            return true;
        }
        if let (Some(s_d), Some(e_d)) = (s, e_date) {
            if s_d == e_d {
                return true;
            }
        }
        false
    }

    pub fn get_filtered_pvp_records(&self) -> Vec<BattleRecord> {
        let all = self.get_or_load_all_records();
        let s = *self.start_date.read().unwrap_or_else(|e| e.into_inner());
        let e_date = *self.end_date.read().unwrap_or_else(|e| e.into_inner());
        let d = *self.days.read().unwrap_or_else(|e| e.into_inner());
        let selected_account = self.get_selected_account();
        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();

        let matches_acc = |r: &BattleRecord| -> bool {
            if let Some(ref sel) = selected_account {
                let clean_r = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                let clean_sel = sel.strip_prefix("player_").unwrap_or(sel).trim();
                clean_r == clean_sel
            } else if ignore_non_main && !main_uids.is_empty() {
                let clean_r = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                !clean_r.is_empty() && main_uids.iter().any(|u| {
                    let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                    clean_u == clean_r
                })
            } else {
                true
            }
        };

        let iter = all.iter().filter(|r| r.battle_type == "pvp" && matches_acc(r));
        if s.is_none() && e_date.is_none() && d.is_none() {
            iter.cloned().collect()
        } else {
            crate::analyzer::filter_records_by_date(iter, s, e_date, d)
        }
    }

    pub fn get_filtered_healing_records(&self, mode: FilterMode) -> Vec<BattleRecord> {
        let all = self.get_or_load_all_records();
        let s = *self.start_date.read().unwrap_or_else(|e| e.into_inner());
        let e_date = *self.end_date.read().unwrap_or_else(|e| e.into_inner());
        let d = *self.days.read().unwrap_or_else(|e| e.into_inner());
        let selected_account = self.get_selected_account();
        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();

        let matches_acc = |r: &BattleRecord| -> bool {
            if let Some(ref sel) = selected_account {
                let clean_r = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                let clean_sel = sel.strip_prefix("player_").unwrap_or(sel).trim();
                clean_r == clean_sel
            } else if ignore_non_main && !main_uids.is_empty() {
                let clean_r = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                !clean_r.is_empty() && main_uids.iter().any(|u| {
                    let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                    clean_u == clean_r
                })
            } else {
                true
            }
        };

        let iter = all.iter().filter(|r| {
            if !matches_acc(r) {
                return false;
            }
            match mode {
                FilterMode::PvP => r.battle_type == "pvp",
                FilterMode::Motte => r.battle_type == "motte",
                FilterMode::Barbarian => r.battle_type == "barbarian",
                FilterMode::Fort => r.battle_type == "fort" || r.battle_type == "fort_combat",
                FilterMode::AllForts => matches!(r.battle_type.as_str(), "motte" | "fort" | "fort_combat"),
                FilterMode::AllTargets => matches!(r.battle_type.as_str(), "motte" | "fort" | "fort_combat" | "barbarian"),
                FilterMode::AllRewards => r.battle_type != "pvp",
                FilterMode::Gathering => false,
            }
        });

        if s.is_none() && e_date.is_none() && d.is_none() {
            iter.cloned().collect()
        } else {
            crate::analyzer::filter_records_by_date(iter, s, e_date, d)
        }
    }

    pub fn compute_pvp_and_healing_summaries(
        &self,
        mode: FilterMode,
        is_single_day: bool,
        healing_speed_bonus: f64,
        alliance_helps_count: u32,
        vip_level: u32,
    ) -> (crate::analyzer::PvpDashboardStats, usize, crate::analyzer::HealingSummary) {
        let all = self.get_or_load_all_records();
        let s = *self.start_date.read().unwrap_or_else(|e| e.into_inner());
        let e_date = *self.end_date.read().unwrap_or_else(|e| e.into_inner());
        let d = *self.days.read().unwrap_or_else(|e| e.into_inner());
        let (s_bound, e_bound) = crate::analyzer::resolve_date_bounds(s, e_date, d);

        let selected_account = self.get_selected_account();
        let main_uids = self.get_main_account_uids();
        let ignore_non_main = self.get_ignore_non_main_reports();
        let clean_sel = selected_account
            .as_deref()
            .map(|sel| sel.strip_prefix("player_").unwrap_or(sel).trim());

        let mut pvp_refs: Vec<&BattleRecord> = Vec::new();
        let mut heal_refs: Vec<&BattleRecord> = Vec::new();

        for r in all.iter() {
            let matches_acc = if let Some(sel) = clean_sel {
                let clean_r = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                clean_r == sel
            } else if ignore_non_main && !main_uids.is_empty() {
                let clean_r = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();
                !clean_r.is_empty()
                    && main_uids.iter().any(|u| {
                        let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                        clean_u == clean_r
                    })
            } else {
                true
            };
            if !matches_acc || !crate::analyzer::record_in_date_bounds(r, s_bound, e_bound) {
                continue;
            }
            let is_pvp = r.battle_type == "pvp";
            if is_pvp {
                pvp_refs.push(r);
            }
            let matches_heal = match mode {
                FilterMode::PvP => is_pvp,
                FilterMode::Motte => r.battle_type == "motte",
                FilterMode::Barbarian => r.battle_type == "barbarian",
                FilterMode::Fort => r.battle_type == "fort" || r.battle_type == "fort_combat",
                FilterMode::AllForts => matches!(r.battle_type.as_str(), "motte" | "fort" | "fort_combat"),
                FilterMode::AllTargets => matches!(r.battle_type.as_str(), "motte" | "fort" | "fort_combat" | "barbarian"),
                FilterMode::AllRewards => !is_pvp,
                FilterMode::Gathering => false,
            };
            if matches_heal {
                heal_refs.push(r);
            }
        }

        let pvp_count = pvp_refs.len();
        let pvp_stats = crate::analyzer::compute_pvp_dashboard_analytics(&pvp_refs, is_single_day);
        let healing_summary = crate::analyzer::compute_healing_summary(
            &heal_refs,
            healing_speed_bonus,
            alliance_helps_count,
            vip_level,
        );
        (pvp_stats, pvp_count, healing_summary)
    }

}
