pub mod ap_economics;
pub mod pvp;

#[cfg(test)]
mod tests;

pub use ap_economics::*;
pub use pvp::*;

use std::collections::HashMap;
use chrono::{DateTime, Duration, NaiveDate, Utc};

use crate::model::{BattleRecord, ItemDrop, ItemStat, PlunderTierStat, Statistics};

pub fn current_date_vn() -> NaiveDate {
    (Utc::now() + Duration::try_hours(7).unwrap_or_else(|| Duration::hours(7))).date_naive()
}

pub fn get_record_date_vn(r: &BattleRecord) -> Option<NaiveDate> {
    if let Some(d) = parse_date_str(&r.time_vn) {
        return Some(d);
    }
    if r.time_raw > 0 {
        let secs = if r.time_raw > 100_000_000_000 {
            r.time_raw / 1_000_000
        } else {
            r.time_raw
        };
        // VN timezone is UTC+7 (25,200 seconds)
        if let Some(dt) = DateTime::from_timestamp(secs + 25_200, 0) {
            return Some(dt.date_naive());
        }
    }
    None
}

fn parse_single_date_token(token: &str) -> Option<NaiveDate> {
    let mut parts = [""; 4];
    let mut count = 0;
    for part in token.split(['-', '/', '.']) {
        if count < 4 {
            parts[count] = part;
            count += 1;
        } else {
            return None;
        }
    }
    if count == 3 {
        let p0 = parts[0];
        let p1 = parts[1];
        let p2 = parts[2];
        if p0.len() == 4 && (1..=2).contains(&p1.len()) && (1..=2).contains(&p2.len()) {
            if let (Ok(y), Ok(m), Ok(d)) = (
                p0.parse::<i32>(),
                p1.parse::<u32>(),
                p2.parse::<u32>(),
            ) {
                if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                    return Some(date);
                }
            }
        }
        if p2.len() == 4 && (1..=2).contains(&p0.len()) && (1..=2).contains(&p1.len()) {
            if let (Ok(d), Ok(m), Ok(y)) = (
                p0.parse::<u32>(),
                p1.parse::<u32>(),
                p2.parse::<i32>(),
            ) {
                if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                    return Some(date);
                }
            }
        }
    }
    None
}

pub fn parse_date_str(d_str: &str) -> Option<NaiveDate> {
    let clean = d_str.trim();
    if clean.is_empty() {
        return None;
    }

    // Fast path: standard YYYY-MM-DD (e.g. "2026-11-14 12:00:00" or "2026-11-14")
    if clean.len() >= 10 {
        let b = clean.as_bytes();
        if b[4] == b'-' && b[7] == b'-' {
            if let (Ok(y), Ok(m), Ok(d)) = (
                std::str::from_utf8(&b[0..4]).unwrap_or("").parse::<i32>(),
                std::str::from_utf8(&b[5..7]).unwrap_or("").parse::<u32>(),
                std::str::from_utf8(&b[8..10]).unwrap_or("").parse::<u32>(),
            ) {
                if let Some(date) = NaiveDate::from_ymd_opt(y, m, d) {
                    return Some(date);
                }
            }
        }
    }

    if let Some(d) = parse_single_date_token(clean) {
        return Some(d);
    }

    if let Some(first_word) = clean.split_whitespace().next() {
        if first_word != clean {
            if let Some(d) = parse_single_date_token(first_word) {
                return Some(d);
            }
        }
    }

    if let Ok(d) = NaiveDate::parse_from_str(clean, "%Y-%m-%d") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(clean, "%d/%m/%Y") {
        return Some(d);
    }
    if let Ok(d) = NaiveDate::parse_from_str(clean, "%d-%m-%Y") {
        return Some(d);
    }

    for word in clean.split_whitespace() {
        if word != clean {
            if let Some(d) = parse_single_date_token(word) {
                return Some(d);
            }
        }
    }

    None
}

pub fn resolve_date_bounds(
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    days: Option<u32>,
) -> (Option<NaiveDate>, Option<NaiveDate>) {
    if let Some(d) = days {
        if d > 0 {
            let today = current_date_vn();
            let start = today
                - Duration::try_days((d - 1) as i64)
                    .unwrap_or_else(|| Duration::days((d - 1) as i64));
            return (Some(start), Some(today));
        }
    }
    match (start_date, end_date) {
        (Some(s), Some(e)) if s > e => (Some(e), Some(s)),
        other => other,
    }
}

pub fn record_in_date_bounds(
    r: &BattleRecord,
    s_date: Option<NaiveDate>,
    e_date: Option<NaiveDate>,
) -> bool {
    if s_date.is_none() && e_date.is_none() {
        return true;
    }
    let Some(d) = get_record_date_vn(r) else {
        return false;
    };
    if let Some(s) = s_date {
        if d < s {
            return false;
        }
    }
    if let Some(e) = e_date {
        if d > e {
            return false;
        }
    }
    true
}

pub fn filter_records_by_date<'a>(
    records: impl IntoIterator<Item = &'a BattleRecord>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    days: Option<u32>,
) -> Vec<BattleRecord> {
    let (s_date, e_date) = resolve_date_bounds(start_date, end_date, days);

    records
        .into_iter()
        .filter(|r| record_in_date_bounds(r, s_date, e_date))
        .cloned()
        .collect()
}

pub fn get_latest_records<'a>(records: &'a [BattleRecord], limit: usize) -> Vec<&'a BattleRecord> {
    let mut sorted: Vec<&'a BattleRecord> = records.iter().collect();
    sorted.sort_by(|a, b| {
        b.time_raw.cmp(&a.time_raw).then_with(|| b.time_vn.cmp(&a.time_vn))
    });
    sorted.truncate(limit);
    sorted
}

pub fn generate_statistics(records: &[BattleRecord]) -> Statistics {
    if records.is_empty() {
        return Statistics::default();
    }

    let total_battles = records.len();
    let total_dmg: i32 = records.iter().map(|r| r.damage_pct).sum();
    let avg_dmg = (total_dmg as f64) / (total_battles as f64);
    let min_dmg = records.iter().map(|r| r.damage_pct).min().unwrap_or(0);
    let max_dmg = records.iter().map(|r| r.damage_pct).max().unwrap_or(0);

    let mut item_stats: HashMap<(u32, u32), ItemStat> = HashMap::new();
    let mut battle_items: HashMap<(u32, u32), (&ItemDrop, i64)> = HashMap::new();

    for r in records {
        for it in &r.items {
            battle_items
                .entry((it.itype, it.sub_type))
                .and_modify(|(_, sum)| *sum += it.value)
                .or_insert((it, it.value));
        }

        for (&(itype, sub_type), &(sample_it, battle_qty)) in &battle_items {
            let entry = item_stats.entry((itype, sub_type)).or_insert_with(|| {
                let cat = crate::loot_catalog::LootCatalog::determine_category(itype, sub_type);
                ItemStat {
                    itype,
                    sub_type,
                    name_vi: sample_it.name_vi.clone(),
                    name_en: sample_it.name_en.clone(),
                    category: cat.to_string(),
                    sprites: sample_it.sprites.clone(),
                    pic: sample_it.pic.clone(),
                    total_quantity: 0,
                    battle_count: 0,
                    max_in_battle: 0,
                    min_in_battle: i64::MAX,
                    avg_per_battle: 0.0,
                    by_battle_type: HashMap::new(),
                }
            });

            entry.total_quantity += battle_qty;
            entry.battle_count += 1;
            entry.max_in_battle = entry.max_in_battle.max(battle_qty);
            entry.min_in_battle = entry.min_in_battle.min(battle_qty);

            let btype = if r.battle_type.is_empty() { "other" } else { r.battle_type.as_str() };
            if let Some(val) = entry.by_battle_type.get_mut(btype) {
                *val += battle_qty;
            } else {
                entry.by_battle_type.insert(btype.to_string(), battle_qty);
            }
        }

        battle_items.clear();
    }

    for stat in item_stats.values_mut() {
        stat.avg_per_battle =
            ((stat.total_quantity as f64) / (total_battles as f64) * 10.0).round() / 10.0;
    }

    let final_item_stats: HashMap<String, ItemStat> = item_stats
        .into_iter()
        .map(|((itype, sub_type), stat)| (format!("{}_{}", itype, sub_type), stat))
        .collect();

    #[allow(dead_code)]
    struct TierAccum {
        tier: i32,
        count: usize,
        min_dmg: i32,
        max_dmg: i32,
        sum_dmg: i32,
        sum_crystals: i64,
        sum_res_packs: i64,
        sum_tomes: i64,
        sum_heal_spd: i64,
        sum_univ_spd: i64,
        starlight: i64,
    }

    let mut tier_map: HashMap<i32, TierAccum> = HashMap::new();

    for r in records {
        let entry = tier_map.entry(r.plunder_tier).or_insert_with(|| TierAccum {
            tier: r.plunder_tier,
            count: 0,
            min_dmg: i32::MAX,
            max_dmg: i32::MIN,
            sum_dmg: 0,
            sum_crystals: 0,
            sum_res_packs: 0,
            sum_tomes: 0,
            sum_heal_spd: 0,
            sum_univ_spd: 0,
            starlight: 0,
        });

        entry.count += 1;
        entry.min_dmg = entry.min_dmg.min(r.damage_pct);
        entry.max_dmg = entry.max_dmg.max(r.damage_pct);
        entry.sum_dmg += r.damage_pct;
        entry.sum_crystals += r.item_quantity(1, 9);
        entry.sum_res_packs += r.total_resources_breakdown().choice_packs;
        entry.sum_tomes += r.item_quantity(2, 130);
        entry.sum_heal_spd += r.heal_speedup_minutes();
        entry.sum_univ_spd += r.univ_speedup_minutes();
        entry.starlight += r.item_quantity(2, 9998);
    }

    let mut plunder_breakdown = HashMap::new();
    for (tier, accum) in tier_map {
        let count_f = if accum.count > 0 { accum.count as f64 } else { 1.0 };
        let min_d = if accum.count > 0 { accum.min_dmg } else { 0 };
        let max_d = if accum.count > 0 { accum.max_dmg } else { 0 };
        let avg_d = if accum.count > 0 {
            ((accum.sum_dmg as f64 / count_f) * 10.0).round() / 10.0
        } else {
            0.0
        };

        let avg_c = (accum.sum_crystals as f64 / count_f).round() as i64;
        let avg_r = (accum.sum_res_packs as f64 / count_f).round() as i64;
        let avg_t = (accum.sum_tomes as f64 / count_f).round() as i64;
        let avg_h = (accum.sum_heal_spd as f64 / count_f).round() as i64;
        let avg_u = (accum.sum_univ_spd as f64 / count_f).round() as i64;

        plunder_breakdown.insert(
            tier,
            PlunderTierStat {
                tier,
                count: accum.count,
                min_dmg: min_d,
                max_dmg: max_d,
                avg_dmg: avg_d,
                avg_crystal: avg_c,
                avg_res_packs: avg_r,
                avg_tomes: avg_t,
                avg_heal_spd: avg_h,
                avg_univ_spd: avg_u,
                starlight: accum.starlight,
            },
        );
    }

    Statistics {
        total_battles,
        avg_damage_pct: (avg_dmg * 10.0).round() / 10.0,
        min_damage_pct: min_dmg,
        max_damage_pct: max_dmg,
        item_stats: final_item_stats,
        plunder_breakdown,
    }
}

#[inline]
pub fn calculate_ap_cost_from_lvl(battle_type: &str, lvl: u32) -> i64 {
    match battle_type {
        "fort" => {
            if lvl <= 10 { 150 } else { 300 }
        }
        "motte" => {
            if lvl <= 10 { 150 } else { 300 }
        }
        "barbarian" => {
            if lvl <= 40 { 40 } else { 80 }
        }
        _ => 0,
    }
}

#[allow(dead_code)]
pub fn calculate_ap_cost(battle_type: &str, target_level: &str) -> i64 {
    let lvl: u32 = if let Ok(n) = target_level.trim().parse::<u32>() {
        n
    } else {
        target_level
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
    };

    calculate_ap_cost_from_lvl(battle_type, lvl)
}

#[inline]
pub fn parse_target_level_from_str(target_level: &str, target: &str) -> u32 {
    if let Ok(n) = target_level.trim().parse::<u32>() {
        return n;
    }
    let parsed = target_level
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    if parsed > 0 {
        parsed
    } else {
        // Strip trailing count e.g. (x27) so kill count is not mistaken for a level
        let lower = target.to_lowercase();
        let target_clean = if let Some(idx) = lower.rfind("(x") {
            &target[..idx]
        } else {
            target
        };
        target_clean
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|s| s.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
    }
}

pub fn calculate_record_ap_cost(r: &BattleRecord) -> i64 {
    if !matches!(r.battle_type.as_str(), "motte" | "fort" | "barbarian") {
        return 0;
    }
    let lvl = parse_target_level_from_str(&r.target_level, &r.target);
    calculate_ap_cost_from_lvl(&r.battle_type, lvl)
}
