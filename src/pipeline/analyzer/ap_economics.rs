use std::collections::HashMap;
use chrono::Duration;
use serde::{Deserialize, Serialize};

use crate::model::BattleRecord;
use super::{
    calculate_ap_cost_from_lvl, calculate_record_ap_cost, current_date_vn, get_record_date_vn,
    parse_target_level_from_str,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyApSpeedupStat {
    pub date_label: String,
    pub speedup_hours: f64,
    pub ap_consumed: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TargetRoiBenchmark {
    pub target_name: String,
    pub unit_ap_cost: i64,
    pub battle_count: usize,
    pub avg_speedup_mins: f64,
    #[serde(default)]
    pub total_speedup_mins: i64,
    pub speedup_mins_per_1k_ap: f64,
    pub covenant_drop_rate: f64,
    pub avg_gems: f64,
    pub tier_badge: String,
    #[serde(default)]
    pub battle_type: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub severely_wounded_total: u64,
    #[serde(default)]
    pub avg_severely_wounded: f64,
    #[serde(default)]
    pub severely_wounded_t4: u64,
    #[serde(default)]
    pub severely_wounded_t5: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApEconomics {
    pub total_ap_consumed: i64,
    pub total_ap_recovered: i64,
    pub net_ap_spent: i64,
    pub rebate_pct: f64,
    pub speedup_mins_per_1k_ap: f64,
    pub gems_per_1k_ap: f64,
    pub daily_timeline: Vec<DailyApSpeedupStat>,
    pub target_benchmarks: Vec<TargetRoiBenchmark>,
}

pub fn compute_ap_economics(active_records: &[BattleRecord], vault_records: &[BattleRecord]) -> ApEconomics {
    let mut total_ap_consumed = 0i64;
    let mut total_ap_recovered = 0i64;
    let mut total_speedup_mins = 0i64;
    let mut total_gems = 0i64;

    // Index available fort_combat records from vault (and active) for correlating severely wounded troops to fort loot reports
    let mut fort_combats: Vec<&BattleRecord> = vault_records
        .iter()
        .chain(active_records.iter())
        .filter(|r| r.battle_type == "fort_combat" && r.severely_wounded_taken > 0)
        .collect();
    fort_combats.sort_by(|a, b| a.time_raw.cmp(&b.time_raw).then_with(|| a.mail_id.cmp(&b.mail_id)));
    fort_combats.dedup_by(|a, b| a.time_raw == b.time_raw && a.mail_id == b.mail_id);

    let mut matched_combat = vec![false; fort_combats.len()];

    struct TargetAccumulator {
        battle_type: String,
        level: u32,
        name: String,
        unit_ap: i64,
        count: usize,
        speedup_mins: i64,
        gems: i64,
        covenant_battles: usize,
        severely_wounded_total: u64,
        severely_wounded_t4: u64,
        severely_wounded_t5: u64,
    }

    let mut target_map: HashMap<(String, u32), TargetAccumulator> = HashMap::new();

    for r in active_records {
        if !matches!(r.battle_type.as_str(), "motte" | "fort" | "barbarian") {
            continue;
        }

        let lvl = parse_target_level_from_str(&r.target_level, &r.target);
        let ap_cost = calculate_ap_cost_from_lvl(&r.battle_type, lvl);
        total_ap_consumed += ap_cost;
        total_ap_recovered += r.ap_breakdown().total_ap_points();

        let spd = r.total_speedup_minutes();
        total_speedup_mins += spd;

        let gems = r.compute_gems();
        total_gems += gems;

        let has_covenant = r.items.iter().any(|it| it.itype == 2 && it.sub_type == 109);
        let (wounded, (t4, t5)) = if r.battle_type == "fort" && r.severely_wounded_taken == 0 {
            // Find paired fort_combat record with closest time within +/- 10 seconds (10,000,000 micros)
            let mut best_match: Option<(usize, &BattleRecord)> = None;
            let mut best_diff = i64::MAX;
            let clean_r_acc = r.account_id.strip_prefix("player_").unwrap_or(&r.account_id).trim();

            if r.time_raw > 0 {
                let min_t = r.time_raw.saturating_sub(10_000_000).max(1);
                let max_t = r.time_raw.saturating_add(10_000_000);
                let lo = fort_combats.partition_point(|fc| fc.time_raw < min_t);
                for (offset, fc) in fort_combats[lo..].iter().enumerate() {
                    if fc.time_raw > max_t {
                        break;
                    }
                    let idx = lo + offset;
                    if matched_combat[idx] {
                        continue;
                    }
                    let clean_fc_acc = fc.account_id.strip_prefix("player_").unwrap_or(&fc.account_id).trim();
                    if !clean_r_acc.is_empty() && !clean_fc_acc.is_empty() && clean_r_acc != clean_fc_acc {
                        continue;
                    }
                    let diff = (r.time_raw - fc.time_raw).abs();
                    if diff < best_diff {
                        best_diff = diff;
                        best_match = Some((idx, fc));
                    }
                }
            } else if !r.time_vn.is_empty() {
                for (idx, fc) in fort_combats.iter().enumerate() {
                    if fc.time_raw > 0 {
                        break;
                    }
                    if matched_combat[idx] {
                        continue;
                    }
                    let clean_fc_acc = fc.account_id.strip_prefix("player_").unwrap_or(&fc.account_id).trim();
                    if !clean_r_acc.is_empty() && !clean_fc_acc.is_empty() && clean_r_acc != clean_fc_acc {
                        continue;
                    }
                    if r.time_vn == fc.time_vn {
                        best_match = Some((idx, fc));
                        break;
                    }
                }
            }

            if let Some((idx, fc)) = best_match {
                matched_combat[idx] = true;
                (fc.severely_wounded_taken, fc.troop_tier_breakdown())
            } else {
                (0, (0, 0))
            }
        } else if r.severely_wounded_taken > 0 {
            (r.severely_wounded_taken, r.troop_tier_breakdown())
        } else {
            (0, (0, 0))
        };

        let key = (r.battle_type.clone(), lvl);
        let entry = target_map.entry(key).or_insert_with(|| {
            let name = match r.battle_type.as_str() {
                "fort" if lvl > 10 => format!("Fort Lvl {} (KvK)", lvl),
                "fort" if lvl > 0 => format!("Fort Lvl {}", lvl),
                "fort" => "Fort".to_string(),
                "motte" if lvl > 0 => format!("Motte Lvl {}", lvl),
                "motte" => "Motte".to_string(),
                "barbarian" if lvl > 0 => {
                    crate::model::get_npc_name_by_level(lvl)
                        .unwrap_or_else(|| format!("Lvl {} Barbarians", lvl))
                }
                "barbarian" => "Barbarians".to_string(),
                _ => {
                    if lvl > 0 {
                        format!("{} Lvl {}", r.battle_type, lvl)
                    } else if !r.target.is_empty() {
                        r.target.clone()
                    } else {
                        r.battle_type.clone()
                    }
                }
            };
            TargetAccumulator {
                battle_type: r.battle_type.clone(),
                level: lvl,
                name,
                unit_ap: ap_cost,
                count: 0,
                speedup_mins: 0,
                gems: 0,
                covenant_battles: 0,
                severely_wounded_total: 0,
                severely_wounded_t4: 0,
                severely_wounded_t5: 0,
            }
        });

        entry.count += 1;
        entry.speedup_mins += spd;
        entry.gems += gems;
        entry.severely_wounded_total += wounded;
        entry.severely_wounded_t4 += t4;
        entry.severely_wounded_t5 += t5;
        if has_covenant {
            entry.covenant_battles += 1;
        }
    }

    let net_ap_spent = total_ap_consumed - total_ap_recovered;
    let rebate_pct = if total_ap_consumed > 0 {
        (total_ap_recovered as f64 / total_ap_consumed as f64) * 100.0
    } else {
        0.0
    };

    let speedup_mins_per_1k_ap = if total_ap_consumed > 0 {
        total_speedup_mins as f64 / (total_ap_consumed as f64 / 1000.0)
    } else {
        0.0
    };

    let gems_per_1k_ap = if total_ap_consumed > 0 {
        total_gems as f64 / (total_ap_consumed as f64 / 1000.0)
    } else {
        0.0
    };

    const AP_TIMELINE_DAYS: usize = 28;
    let today = current_date_vn();
    let min_date = today - Duration::days((AP_TIMELINE_DAYS - 1) as i64);
    let min_epoch_sec = min_date.and_hms_opt(0, 0, 0).map(|dt| dt.and_utc().timestamp() - 7 * 3600);
    let mut day_stats = [(0i64, 0i64); AP_TIMELINE_DAYS];

    for r in vault_records {
        if !matches!(r.battle_type.as_str(), "motte" | "fort" | "barbarian") {
            continue;
        }
        if let Some(min_sec) = min_epoch_sec {
            if r.time_raw > 0 {
                let r_sec = if r.time_raw > 100_000_000_000 { r.time_raw / 1_000_000 } else { r.time_raw };
                if r_sec < min_sec {
                    continue;
                }
            }
        }
        if let Some(d) = get_record_date_vn(r) {
            if d >= min_date && d <= today {
                let day_idx = (d - min_date).num_days() as usize;
                if day_idx < AP_TIMELINE_DAYS {
                    day_stats[day_idx].0 += r.total_speedup_minutes();
                    day_stats[day_idx].1 += calculate_record_ap_cost(r);
                }
            }
        }
    }

    let mut daily_timeline = Vec::with_capacity(AP_TIMELINE_DAYS);
    for (idx, stat) in day_stats.iter().enumerate() {
        let target_date = min_date + Duration::days(idx as i64);
        let date_label = if idx == AP_TIMELINE_DAYS - 1 {
            "Today".to_string()
        } else {
            target_date.format("%d/%m").to_string()
        };
        daily_timeline.push(DailyApSpeedupStat {
            date_label,
            speedup_hours: stat.0 as f64 / 60.0,
            ap_consumed: stat.1,
        });
    }

    let mut target_benchmarks: Vec<TargetRoiBenchmark> = target_map
        .into_values()
        .filter(|g| g.count > 0)
        .map(|g| {
            let avg_speedup = g.speedup_mins as f64 / g.count as f64;
            let group_ap = g.count as i64 * g.unit_ap;
            let spd_per_1k = if group_ap > 0 {
                g.speedup_mins as f64 / (group_ap as f64 / 1000.0)
            } else {
                0.0
            };
            let covenant_rate = (g.covenant_battles as f64 / g.count as f64) * 100.0;
            let avg_gems = g.gems as f64 / g.count as f64;
            let avg_wounded = g.severely_wounded_total as f64 / g.count as f64;

            let tier_badge = if spd_per_1k >= 1000.0 {
                "TIER S+"
            } else if spd_per_1k >= 700.0 {
                "TIER S"
            } else if spd_per_1k >= 400.0 {
                "TIER A"
            } else {
                "TIER B"
            };

            TargetRoiBenchmark {
                target_name: g.name,
                unit_ap_cost: g.unit_ap,
                battle_count: g.count,
                avg_speedup_mins: avg_speedup,
                total_speedup_mins: g.speedup_mins,
                speedup_mins_per_1k_ap: spd_per_1k,
                covenant_drop_rate: covenant_rate,
                avg_gems,
                tier_badge: tier_badge.to_string(),
                battle_type: g.battle_type,
                level: g.level,
                severely_wounded_total: g.severely_wounded_total,
                avg_severely_wounded: avg_wounded,
                severely_wounded_t4: g.severely_wounded_t4,
                severely_wounded_t5: g.severely_wounded_t5,
            }
        })
        .collect();

    target_benchmarks.sort_by(|a, b| {
        b.speedup_mins_per_1k_ap
            .partial_cmp(&a.speedup_mins_per_1k_ap)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.battle_count.cmp(&a.battle_count))
            .then_with(|| b.level.cmp(&a.level))
            .then_with(|| a.target_name.cmp(&b.target_name))
    });

    ApEconomics {
        total_ap_consumed,
        total_ap_recovered,
        net_ap_spent,
        rebate_pct,
        speedup_mins_per_1k_ap,
        gems_per_1k_ap,
        daily_timeline,
        target_benchmarks,
    }
}
