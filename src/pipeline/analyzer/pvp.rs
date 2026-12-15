use std::collections::HashMap;
use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};

use crate::model::{BattleRecord, TroopCombatStats};
use super::{current_date_vn, get_record_date_vn};

pub fn aggregate_troop_combat_stats<T: std::borrow::Borrow<BattleRecord>>(
    records: &[T],
) -> Vec<TroopCombatStats> {
    let mut map: HashMap<(u32, u32, String, String, String), TroopCombatStats> = HashMap::new();

    for rec_ref in records {
        let rec = rec_ref.borrow();
        if rec.battle_type != "pvp" {
            continue;
        }
        let primary_name = if rec.primary_commander_id > 0 {
            crate::classifier::get_commander_name(rec.primary_commander_id)
        } else {
            rec.primary_commander_name.clone()
        };
        let secondary_name = if rec.secondary_commander_id > 0 {
            crate::classifier::get_commander_name(rec.secondary_commander_id)
        } else {
            rec.secondary_commander_name.clone()
        };
        let combat_type = match rec.pvp_combat_type.as_str() {
            "rally" => "rally".to_string(),
            "garrison" => "garrison".to_string(),
            _ => "open-field".to_string(),
        };
        let key = (
            rec.primary_commander_id,
            rec.secondary_commander_id,
            primary_name.clone(),
            secondary_name.clone(),
            combat_type.clone(),
        );
        let entry = map.entry(key).or_insert_with(|| TroopCombatStats {
            primary_commander_id: rec.primary_commander_id,
            primary_commander_name: primary_name,
            secondary_commander_id: rec.secondary_commander_id,
            secondary_commander_name: secondary_name,
            primary_is_expertised: rec.primary_is_expertised,
            secondary_is_expertised: rec.secondary_is_expertised,
            combat_type,
            ..Default::default()
        });
        if rec.primary_is_expertised {
            entry.primary_is_expertised = true;
        }
        if rec.secondary_is_expertised {
            entry.secondary_is_expertised = true;
        }
        entry.kp_gained += rec.kp_gained;
        entry.kp_lost += rec.kp_lost;
        entry.dead_dealt += rec.dead_dealt;
        entry.dead_taken += rec.dead_taken;
        entry.severely_wounded_dealt += rec.severely_wounded_dealt;
        entry.severely_wounded_taken += rec.severely_wounded_taken;
        entry.battle_count += 1;
    }

    let mut list: Vec<TroopCombatStats> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.kills_dealt()
            .cmp(&a.kills_dealt())
            .then_with(|| {
                b.kp_gained
                    .partial_cmp(&a.kp_gained)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| b.battle_count.cmp(&a.battle_count))
    });
    list
}

pub fn aggregate_troop_sessions(records: &[BattleRecord]) -> Vec<TroopCombatStats> {
    let mut pvp_records: Vec<&BattleRecord> = records
        .iter()
        .filter(|r| r.battle_type == "pvp")
        .collect();
    pvp_records.sort_by_key(|r| r.time_raw);

    let mut sessions: Vec<TroopCombatStats> = Vec::new();
    let max_gap_micros: i64 = 20 * 60 * 1_000_000; // 20 minutes

    for rec in pvp_records {
        let primary_name = if rec.primary_commander_id > 0 {
            crate::classifier::get_commander_name(rec.primary_commander_id)
        } else {
            rec.primary_commander_name.clone()
        };
        let secondary_name = if rec.secondary_commander_id > 0 {
            crate::classifier::get_commander_name(rec.secondary_commander_id)
        } else {
            rec.secondary_commander_name.clone()
        };
        let combat_type = match rec.pvp_combat_type.as_str() {
            "rally" => "rally".to_string(),
            "garrison" => "garrison".to_string(),
            _ => "open-field".to_string(),
        };

        let raw_key = if !rec.pvp_troop_key.is_empty() {
            rec.pvp_troop_key.clone()
        } else {
            format!("cmdr_{}_{}_{}", rec.primary_commander_id, rec.secondary_commander_id, rec.time_raw / (1_000_000 * 900))
        };

        // Find active session matching raw_key that hasn't died and is within max_gap_micros
        let existing_idx = sessions.iter().rposition(|s| {
            s.session_key == raw_key 
                && !s.is_death 
                && (rec.time_raw - s.last_time_raw).abs() <= max_gap_micros
        });

        if let Some(idx) = existing_idx {
            let s = &mut sessions[idx];
            if rec.primary_is_expertised {
                s.primary_is_expertised = true;
            }
            if rec.secondary_is_expertised {
                s.secondary_is_expertised = true;
            }
            s.kp_gained += rec.kp_gained;
            s.kp_lost += rec.kp_lost;
            s.dead_dealt += rec.dead_dealt;
            s.dead_taken += rec.dead_taken;
            s.severely_wounded_dealt += rec.severely_wounded_dealt;
            s.severely_wounded_taken += rec.severely_wounded_taken;
            s.battle_count += 1;
            if rec.is_death {
                s.is_death = true;
            }
            if rec.time_raw > s.last_time_raw {
                s.last_time_raw = rec.time_raw;
                s.last_time_vn = rec.time_vn.clone();
            }
        } else {
            let s = TroopCombatStats {
                primary_commander_id: rec.primary_commander_id,
                primary_commander_name: primary_name,
                secondary_commander_id: rec.secondary_commander_id,
                secondary_commander_name: secondary_name,
                primary_is_expertised: rec.primary_is_expertised,
                secondary_is_expertised: rec.secondary_is_expertised,
                combat_type,
                kp_gained: rec.kp_gained,
                kp_lost: rec.kp_lost,
                dead_dealt: rec.dead_dealt,
                dead_taken: rec.dead_taken,
                severely_wounded_dealt: rec.severely_wounded_dealt,
                severely_wounded_taken: rec.severely_wounded_taken,
                battle_count: 1,
                session_key: raw_key,
                is_death: rec.is_death,
                last_time_raw: rec.time_raw,
                last_time_vn: rec.time_vn.clone(),
            };
            sessions.push(s);
        }
    }

    // Sort descending by last_time_raw (most recent session first on HUD!)
    sessions.sort_by(|a, b| {
        b.last_time_raw
            .cmp(&a.last_time_raw)
            .then_with(|| b.kills_dealt().cmp(&a.kills_dealt()))
    });

    sessions
}

pub fn estimate_t4_t5_breakdown(total_kills: u64, kp: f64) -> (u64, u64) {
    if total_kills == 0 || kp <= 0.0 {
        return (0, 0);
    }
    let k_f = total_kills as f64;
    let t5_raw = (kp - 10.0 * k_f) / 10.0;
    let t5 = t5_raw.clamp(0.0, k_f).round() as u64;
    let t4 = total_kills.saturating_sub(t5);
    (t4, t5)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PvpTimelinePoint {
    pub label: String,
    pub timestamp: i64,
    pub kills_dealt: u64,
    pub kills_taken: u64,
    pub kills_t4_dealt: u64,
    pub kills_t5_dealt: u64,
    pub kills_t4_taken: u64,
    pub kills_t5_taken: u64,
    pub kp_gained: f64,
    pub kp_lost: f64,
    pub trade_ratio_pct: f64,
    pub battle_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PvpDashboardStats {
    pub total_battles: usize,
    pub kills_dealt: u64,
    pub kills_taken: u64,
    pub kills_t4_dealt: u64,
    pub kills_t5_dealt: u64,
    pub kills_t4_taken: u64,
    pub kills_t5_taken: u64,
    pub kp_gained: f64,
    pub kp_lost: f64,
    pub trade_ratio_pct: f64,
    pub top_march: Option<TroopCombatStats>,
    pub timeline: Vec<PvpTimelinePoint>,
    pub is_hourly: bool,
}

pub fn record_hour_vn(r: &BattleRecord) -> Option<u32> {
    if r.time_vn.len() >= 13 {
        let parts: Vec<&str> = r.time_vn.split_whitespace().collect();
        if parts.len() >= 2 {
            if let Some(hour_str) = parts[1].split(':').next() {
                if let Ok(h) = hour_str.parse::<u32>() {
                    if h < 24 {
                        return Some(h);
                    }
                }
            }
        }
    }
    if r.time_raw > 0 {
        let secs = if r.time_raw > 100_000_000_000 {
            r.time_raw / 1_000_000
        } else {
            r.time_raw
        };
        DateTime::from_timestamp(secs, 0).map(|dt| {
            let vn_dt = dt + Duration::try_hours(7).unwrap_or_else(|| Duration::hours(7));
            vn_dt.hour()
        })
    } else {
        None
    }
}

pub fn compute_pvp_dashboard_analytics<T: std::borrow::Borrow<BattleRecord>>(
    records: &[T],
    is_single_day: bool,
) -> PvpDashboardStats {
    let pvp_records: Vec<&BattleRecord> = records
        .iter()
        .map(|r| r.borrow())
        .filter(|r| r.battle_type == "pvp")
        .collect();

    if pvp_records.is_empty() {
        return PvpDashboardStats {
            is_hourly: is_single_day,
            ..Default::default()
        };
    }

    let total_battles = pvp_records.len();
    let mut total_dealt = 0u64;
    let mut total_taken = 0u64;
    let mut total_kp_gained = 0.0f64;
    let mut total_kp_lost = 0.0f64;

    for r in &pvp_records {
        total_dealt += r.kills_dealt();
        total_taken += r.kills_taken();
        total_kp_gained += r.kp_gained;
        total_kp_lost += r.kp_lost;
    }

    let (kills_t4_dealt, kills_t5_dealt) = estimate_t4_t5_breakdown(total_dealt, total_kp_gained);
    let (kills_t4_taken, kills_t5_taken) = estimate_t4_t5_breakdown(total_taken, total_kp_lost);

    let overall_trade_ratio_pct = if total_taken == 0 {
        if total_kp_lost > 0.0 {
            ((total_kp_gained / total_kp_lost) * 100.0 * 10.0).round() / 10.0
        } else if total_dealt > 0 || total_kp_gained > 0.0 {
            100.0
        } else {
            0.0
        }
    } else {
        ((total_dealt as f64 / total_taken as f64) * 100.0 * 10.0).round() / 10.0
    };

    let troop_trades = aggregate_troop_combat_stats(&pvp_records);
    let top_march = troop_trades.into_iter().next();

    let mut timeline: Vec<PvpTimelinePoint> = Vec::new();

    if is_single_day {
        struct HourBucket {
            min_ts: i64,
            kills_dealt: u64,
            kills_taken: u64,
            kp_gained: f64,
            kp_lost: f64,
            battle_count: usize,
        }
        let mut hour_map: HashMap<u32, HourBucket> = HashMap::new();

        for r in &pvp_records {
            let h = record_hour_vn(r).unwrap_or(0);
            let ts = if r.time_raw > 100_000_000_000 {
                r.time_raw / 1_000_000
            } else {
                r.time_raw
            };
            let entry = hour_map.entry(h).or_insert_with(|| HourBucket {
                min_ts: ts,
                kills_dealt: 0,
                kills_taken: 0,
                kp_gained: 0.0,
                kp_lost: 0.0,
                battle_count: 0,
            });
            entry.kills_dealt += r.kills_dealt();
            entry.kills_taken += r.kills_taken();
            entry.kp_gained += r.kp_gained;
            entry.kp_lost += r.kp_lost;
            entry.battle_count += 1;
            if ts > 0 && (entry.min_ts == 0 || ts < entry.min_ts) {
                entry.min_ts = ts;
            }
        }

        let hours: Vec<u32> = (0..24).collect();

        for h in hours {
            if let Some(b) = hour_map.get(&h) {
                let (t4_d, t5_d) = estimate_t4_t5_breakdown(b.kills_dealt, b.kp_gained);
                let (t4_t, t5_t) = estimate_t4_t5_breakdown(b.kills_taken, b.kp_lost);
                let ratio = if b.kills_taken == 0 {
                    if b.kp_lost > 0.0 {
                        ((b.kp_gained / b.kp_lost) * 100.0 * 10.0).round() / 10.0
                    } else if b.kills_dealt > 0 || b.kp_gained > 0.0 {
                        100.0
                    } else {
                        0.0
                    }
                } else {
                    ((b.kills_dealt as f64 / b.kills_taken as f64) * 100.0 * 10.0).round() / 10.0
                };
                timeline.push(PvpTimelinePoint {
                    label: format!("{:02}:00", h),
                    timestamp: b.min_ts,
                    kills_dealt: b.kills_dealt,
                    kills_taken: b.kills_taken,
                    kills_t4_dealt: t4_d,
                    kills_t5_dealt: t5_d,
                    kills_t4_taken: t4_t,
                    kills_t5_taken: t5_t,
                    kp_gained: b.kp_gained,
                    kp_lost: b.kp_lost,
                    trade_ratio_pct: ratio,
                    battle_count: b.battle_count,
                });
            } else {
                timeline.push(PvpTimelinePoint {
                    label: format!("{:02}:00", h),
                    ..Default::default()
                });
            }
        }
    } else {
        struct DayBucket {
            min_ts: i64,
            kills_dealt: u64,
            kills_taken: u64,
            kp_gained: f64,
            kp_lost: f64,
            battle_count: usize,
        }
        let mut day_map: HashMap<NaiveDate, DayBucket> = HashMap::new();

        for r in &pvp_records {
            let d = get_record_date_vn(r).unwrap_or_else(current_date_vn);
            let ts = if r.time_raw > 100_000_000_000 {
                r.time_raw / 1_000_000
            } else {
                r.time_raw
            };
            let entry = day_map.entry(d).or_insert_with(|| DayBucket {
                min_ts: ts,
                kills_dealt: 0,
                kills_taken: 0,
                kp_gained: 0.0,
                kp_lost: 0.0,
                battle_count: 0,
            });
            entry.kills_dealt += r.kills_dealt();
            entry.kills_taken += r.kills_taken();
            entry.kp_gained += r.kp_gained;
            entry.kp_lost += r.kp_lost;
            entry.battle_count += 1;
            if ts > 0 && (entry.min_ts == 0 || ts < entry.min_ts) {
                entry.min_ts = ts;
            }
        }

        let mut dates: Vec<NaiveDate> = day_map.keys().copied().collect();
        dates.sort_unstable();

        if let (Some(first_date), Some(last_date)) = (dates.first().copied(), dates.last().copied()) {
            let day_count = (last_date - first_date).num_days();
            for day_offset in 0..=day_count {
                let d = first_date + Duration::days(day_offset);
                if let Some(b) = day_map.get(&d) {
                    let (t4_d, t5_d) = estimate_t4_t5_breakdown(b.kills_dealt, b.kp_gained);
                    let (t4_t, t5_t) = estimate_t4_t5_breakdown(b.kills_taken, b.kp_lost);
                    let ratio = if b.kills_taken == 0 {
                        if b.kp_lost > 0.0 {
                            ((b.kp_gained / b.kp_lost) * 100.0 * 10.0).round() / 10.0
                        } else if b.kills_dealt > 0 || b.kp_gained > 0.0 {
                            100.0
                        } else {
                            0.0
                        }
                    } else {
                        ((b.kills_dealt as f64 / b.kills_taken as f64) * 100.0 * 10.0).round()
                            / 10.0
                    };
                    timeline.push(PvpTimelinePoint {
                        label: format!("{:02}/{:02}", d.month(), d.day()),
                        timestamp: b.min_ts,
                        kills_dealt: b.kills_dealt,
                        kills_taken: b.kills_taken,
                        kills_t4_dealt: t4_d,
                        kills_t5_dealt: t5_d,
                        kills_t4_taken: t4_t,
                        kills_t5_taken: t5_t,
                        kp_gained: b.kp_gained,
                        kp_lost: b.kp_lost,
                        trade_ratio_pct: ratio,
                        battle_count: b.battle_count,
                    });
                } else {
                    timeline.push(PvpTimelinePoint {
                        label: format!("{:02}/{:02}", d.month(), d.day()),
                        ..Default::default()
                    });
                }
            }
        }
    }

    PvpDashboardStats {
        total_battles,
        kills_dealt: total_dealt,
        kills_taken: total_taken,
        kills_t4_dealt,
        kills_t5_dealt,
        kills_t4_taken,
        kills_t5_taken,
        kp_gained: total_kp_gained,
        kp_lost: total_kp_lost,
        trade_ratio_pct: overall_trade_ratio_pct,
        top_march,
        timeline,
        is_hourly: is_single_day,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealingSummary {
    pub total_severely_wounded: u64,
    pub t4_count: u64,
    pub t5_count: u64,
    pub food_needed: i64,
    pub wood_needed: i64,
    pub stone_needed: i64,
    pub gold_needed: i64,
    pub total_rss_needed: i64,
    pub base_speedup_seconds: u64,
    pub buffed_speedup_seconds: u64,
    pub final_speedup_seconds: u64,
    pub healing_speed_bonus: f64,
    pub alliance_helps_count: u32,
    pub vip_level: u32,
    pub vip_discount_pct: f64,
    pub farmed_heal_speedup_seconds: i64,
    pub farmed_univ_speedup_seconds: i64,
    pub total_farmed_speedup_seconds: i64,
    pub speedup_coverage_pct: f64,
    pub net_speedup_seconds: i64,
    pub farmed_food: i64,
    pub farmed_wood: i64,
    pub farmed_stone: i64,
    pub farmed_gold: i64,
    pub farmed_total_rss: i64,
    pub net_food: i64,
    pub net_wood: i64,
    pub net_stone: i64,
    pub net_gold: i64,
    pub rss_coverage_pct: f64,
}

pub fn compute_healing_summary<T: std::borrow::Borrow<BattleRecord>>(
    records: &[T],
    healing_speed_bonus: f64,
    alliance_helps_count: u32,
    vip_level: u32,
) -> HealingSummary {
    let vip_discount_pct = match vip_level {
        18.. => 15.0,
        16..=17 => 10.0,
        _ => 0.0,
    };

    let mut total_severely_wounded = 0u64;
    let mut t4_count = 0u64;
    let mut t5_count = 0u64;
    let mut food_needed = 0i64;
    let mut wood_needed = 0i64;
    let mut stone_needed = 0i64;
    let mut gold_needed = 0i64;
    let mut base_speedup_seconds = 0u64;

    let mut farmed_heal_mins = 0i64;
    let mut farmed_univ_mins = 0i64;
    let mut farmed_food = 0i64;
    let mut farmed_wood = 0i64;
    let mut farmed_stone = 0i64;
    let mut farmed_gold = 0i64;

    for r_ref in records {
        let r = r_ref.borrow();
        farmed_heal_mins += r.heal_speedup_minutes();
        farmed_univ_mins += r.univ_speedup_minutes();
        let rss = r.total_resources_breakdown();
        farmed_food += rss.food_val;
        farmed_wood += rss.wood_val;
        farmed_stone += rss.stone_val;
        farmed_gold += rss.gold_val;

        if r.severely_wounded_taken > 0 {
            total_severely_wounded += r.severely_wounded_taken;
            let (t4, t5) = r.troop_tier_breakdown();
            t4_count += t4;
            t5_count += t5;

            let cost = r.compute_healing_cost(healing_speed_bonus, 0, vip_level);
            food_needed += cost.food;
            wood_needed += cost.wood;
            stone_needed += cost.stone;
            gold_needed += cost.gold;
            base_speedup_seconds += cost.base_healing_time_secs.round() as u64;
        }
    }

    let base_t4_secs = (t4_count * 3) as f64;
    let base_t5_secs = (t5_count * 4) as f64;
    let buffed_t4_secs = if t4_count == 1 {
        3.0
    } else if healing_speed_bonus > 0.0 {
        base_t4_secs / (1.0 + healing_speed_bonus)
    } else {
        base_t4_secs
    };
    let buffed_t5_secs = if t5_count == 1 {
        3.0
    } else if healing_speed_bonus > 0.0 {
        base_t5_secs / (1.0 + healing_speed_bonus)
    } else {
        base_t5_secs
    };

    let buffed_speedup_seconds = (buffed_t4_secs + buffed_t5_secs).round() as u64;

    // Apply alliance helps per troop tier as modeled in getTime:
    let capped_helps = alliance_helps_count.min(30);
    let final_t4_secs = if capped_helps > 0 && t4_count > 0 {
        if 0.01 * buffed_t4_secs < 180.0 {
            (buffed_t4_secs - (3.0 * capped_helps as f64 * 60.0)).max(0.0)
        } else {
            crate::model::apply_help(capped_helps, buffed_t4_secs)
        }
    } else {
        buffed_t4_secs
    };
    let final_t5_secs = if capped_helps > 0 && t5_count > 0 {
        if 0.01 * buffed_t5_secs < 180.0 {
            (buffed_t5_secs - (3.0 * capped_helps as f64 * 60.0)).max(0.0)
        } else {
            crate::model::apply_help(capped_helps, buffed_t5_secs)
        }
    } else {
        buffed_t5_secs
    };

    let final_speedup_seconds = (final_t4_secs.round() as u64) + (final_t5_secs.round() as u64);

    let total_rss_needed = food_needed + wood_needed + stone_needed + gold_needed;
    let farmed_heal_speedup_seconds = farmed_heal_mins * 60;
    let farmed_univ_speedup_seconds = farmed_univ_mins * 60;
    let total_farmed_speedup_seconds = farmed_heal_speedup_seconds + farmed_univ_speedup_seconds;

    let speedup_coverage_pct = if final_speedup_seconds > 0 {
        ((total_farmed_speedup_seconds as f64 / final_speedup_seconds as f64) * 100.0 * 10.0).round() / 10.0
    } else {
        0.0
    };
    let net_speedup_seconds = total_farmed_speedup_seconds - final_speedup_seconds as i64;

    let farmed_total_rss = farmed_food + farmed_wood + farmed_stone + farmed_gold;
    let rss_coverage_pct = if total_rss_needed > 0 {
        ((farmed_total_rss as f64 / total_rss_needed as f64) * 100.0 * 10.0).round() / 10.0
    } else {
        0.0
    };

    let net_food = farmed_food - food_needed;
    let net_wood = farmed_wood - wood_needed;
    let net_stone = farmed_stone - stone_needed;
    let net_gold = farmed_gold - gold_needed;

    HealingSummary {
        total_severely_wounded,
        t4_count,
        t5_count,
        food_needed,
        wood_needed,
        stone_needed,
        gold_needed,
        total_rss_needed,
        base_speedup_seconds,
        buffed_speedup_seconds,
        final_speedup_seconds,
        healing_speed_bonus,
        alliance_helps_count,
        vip_level,
        vip_discount_pct,
        farmed_heal_speedup_seconds,
        farmed_univ_speedup_seconds,
        total_farmed_speedup_seconds,
        speedup_coverage_pct,
        net_speedup_seconds,
        farmed_food,
        farmed_wood,
        farmed_stone,
        farmed_gold,
        farmed_total_rss,
        net_food,
        net_wood,
        net_stone,
        net_gold,
        rss_coverage_pct,
    }
}
