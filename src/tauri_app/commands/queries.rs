use tauri::State;

use crate::analyzer::{compute_ap_economics, current_date_vn, parse_date_str};
use crate::model::{
    format_num, format_speedup_compact, get_item_conversion, get_item_converted_display_for_lang,
    AppConfig, AppLanguage, BattleRecord, ConvertedValue, DateFilterPreset, FilterMode, ItemStat,
    PinnedItemKey, Statistics,
};
use crate::tauri_app::dto::*;
use crate::watcher::RoKMailWatcher;
use super::{get_cloud_status_for_state, reconcile_sync_worker_config, TauriAppState};

pub fn resolve_date_filter(
    preset: DateFilterPreset,
    date_from: &str,
    date_to: &str,
) -> (
    Option<chrono::NaiveDate>,
    Option<chrono::NaiveDate>,
    Option<u32>,
    String,
    String,
) {
    match preset {
        DateFilterPreset::Yesterday => {
            let yest = current_date_vn() - chrono::Duration::days(1);
            (Some(yest), Some(yest), None, String::new(), String::new())
        }
        DateFilterPreset::Custom => {
            let clean_from = date_from.trim();
            let clean_to = date_to.trim();
            let s = if !clean_from.is_empty() {
                parse_date_str(clean_from)
            } else {
                None
            };
            let e = if !clean_to.is_empty() {
                parse_date_str(clean_to)
            } else {
                None
            };
            (s, e, None, clean_from.to_string(), clean_to.to_string())
        }
        other => (None, None, other.to_days(), String::new(), String::new()),
    }
}

pub fn sum_pinned_catalog_item(
    rec: &BattleRecord,
    canonical_name: &str,
    itype: u32,
    isub: u32,
) -> i64 {
    match canonical_name {
        "Gems" => {
            if !rec.items.is_empty() {
                let converted = rec.compute_gems();
                let extra_named: i64 = rec
                    .items
                    .iter()
                    .filter(|it| {
                        matches!(get_item_conversion(it.itype, it.sub_type), ConvertedValue::Other)
                            && (it.name_en.eq_ignore_ascii_case("Gems")
                                || it.name_vi.eq_ignore_ascii_case("Đá quý")
                                || it.name_vi == "Đá Quý")
                    })
                    .map(|it| it.value)
                    .sum();
                converted + extra_named
            } else {
                rec.item_totals
                    .iter()
                    .filter(|(k, _)| {
                        k.eq_ignore_ascii_case("Gems")
                            || k.as_str() == "Đá quý"
                            || k.as_str() == "Đá Quý"
                    })
                    .map(|(_, &v)| v)
                    .sum()
            }
        }
        "Crystals" => rec.crystal_quantity(),
        "Book of Covenant" => {
            if !rec.items.is_empty() {
                rec.items
                    .iter()
                    .filter(|it| {
                        (it.itype == 2 && it.sub_type == 109)
                            || it.name_en.eq_ignore_ascii_case("Book of Covenant")
                            || it.name_vi.contains("Giao Ước")
                            || it.name_vi.contains("giao ước")
                            || it.name_vi.contains("Ước Nguyện")
                            || it.name_vi.contains("ước nguyện")
                    })
                    .map(|it| it.value)
                    .sum()
            } else {
                rec.item_totals
                    .iter()
                    .filter(|(k, _)| {
                        k.eq_ignore_ascii_case("Book of Covenant")
                            || k.contains("Giao Ước")
                            || k.contains("giao ước")
                            || k.contains("Ước Nguyện")
                            || k.contains("ước nguyện")
                    })
                    .map(|(_, &v)| v)
                    .sum()
            }
        }
        "Arrow of Resistance" => {
            if !rec.items.is_empty() {
                rec.items
                    .iter()
                    .filter(|it| {
                        (it.itype == 2 && it.sub_type == 145)
                            || it.name_en.eq_ignore_ascii_case("Arrow of Resistance")
                            || it.name_vi.contains("Kháng Cự")
                            || it.name_vi.contains("kháng cự")
                            || it.name_vi.contains("Chống Trả")
                            || it.name_vi.contains("chống trả")
                    })
                    .map(|it| it.value)
                    .sum()
            } else {
                rec.item_totals
                    .iter()
                    .filter(|(k, _)| {
                        k.eq_ignore_ascii_case("Arrow of Resistance")
                            || k.contains("Kháng Cự")
                            || k.contains("kháng cự")
                            || k.contains("Chống Trả")
                            || k.contains("chống trả")
                    })
                    .map(|(_, &v)| v)
                    .sum()
            }
        }
        _ => {
            if !rec.items.is_empty() {
                rec.items
                    .iter()
                    .filter(|it| {
                        (it.itype == itype && it.sub_type == isub)
                            || it.name_en.eq_ignore_ascii_case(canonical_name)
                            || it.name_vi.eq_ignore_ascii_case(canonical_name)
                    })
                    .map(|it| it.value)
                    .sum()
            } else {
                rec.item_totals
                    .iter()
                    .filter(|(k, _)| k.eq_ignore_ascii_case(canonical_name))
                    .map(|(_, &v)| v)
                    .sum()
            }
        }
    }
}

fn matches_account_filter(
    rec: &BattleRecord,
    main_uids: &[String],
    selected_account: Option<&str>,
) -> bool {
    let clean_rec = rec
        .account_id
        .strip_prefix("player_")
        .unwrap_or(&rec.account_id)
        .trim();
    if !main_uids.is_empty() {
        let is_main = !clean_rec.is_empty()
            && main_uids.iter().any(|u| {
                let clean_u = u.strip_prefix("player_").unwrap_or(u).trim();
                clean_u == clean_rec
            });
        if !is_main {
            return false;
        }
    }
    if let Some(sel) = selected_account {
        let clean_sel = sel.strip_prefix("player_").unwrap_or(sel).trim();
        if !clean_sel.is_empty() {
            return clean_rec == clean_sel;
        }
    }
    true
}

pub fn build_pinned_chips(
    records: &[BattleRecord],
    pinned_items: &[PinnedItemKey],
    accent_color_hex: &str,
) -> Vec<PinnedChipDto> {
    let mut chips = Vec::with_capacity(pinned_items.len());
    for item_key in pinned_items {
        match item_key {
            PinnedItemKey::SpeedupUniversal => {
                let total_mins: i64 = records.iter().map(|r| r.univ_speedup_minutes()).sum();
                chips.push(PinnedChipDto {
                    id: "SpeedupUniversal".to_string(),
                    label: "SPEEDUP".to_string(),
                    display_val: format_speedup_compact(total_mins),
                    color_hex: "#38bdf8".to_string(),
                });
            }
            PinnedItemKey::SpeedupTraining => {
                let total_mins: i64 = records.iter().map(|r| r.training_speedup_minutes()).sum();
                chips.push(PinnedChipDto {
                    id: "SpeedupTraining".to_string(),
                    label: "TRAIN".to_string(),
                    display_val: format_speedup_compact(total_mins),
                    color_hex: "#fb923c".to_string(),
                });
            }
            PinnedItemKey::SpeedupHealing => {
                let total_mins: i64 = records.iter().map(|r| r.heal_speedup_minutes()).sum();
                chips.push(PinnedChipDto {
                    id: "SpeedupHealing".to_string(),
                    label: "HEAL".to_string(),
                    display_val: format_speedup_compact(total_mins),
                    color_hex: "#34d399".to_string(),
                });
            }
            PinnedItemKey::CatalogItem {
                itype,
                isub,
                canonical_name,
            } => {
                let total: i64 = records
                    .iter()
                    .map(|r| sum_pinned_catalog_item(r, canonical_name, *itype, *isub))
                    .sum();
                let label = match canonical_name.as_str() {
                    "Gems" => "GEMS".to_string(),
                    "Crystals" => "CRYSTALS".to_string(),
                    "Book of Covenant" => "BOOKS".to_string(),
                    "Arrow of Resistance" => "ARROWS".to_string(),
                    other => other.to_uppercase().chars().take(8).collect(),
                };
                let color_hex = match canonical_name.as_str() {
                    "Gems" => "#22d3ee".to_string(),
                    "Crystals" => "#38bdf8".to_string(),
                    "Book of Covenant" => "#fbbf24".to_string(),
                    "Arrow of Resistance" => "#f87171".to_string(),
                    _ => accent_color_hex.to_string(),
                };
                chips.push(PinnedChipDto {
                    id: format!("Catalog:{}:{}:{}", itype, isub, canonical_name),
                    label,
                    display_val: format_num(total),
                    color_hex,
                });
            }
        }
    }
    chips
}

pub fn get_overlay_payload_internal(
    watcher: &RoKMailWatcher,
    cfg: &AppConfig,
    selected_account: Option<&str>,
    idle_secs: u64,
) -> OverlayPayloadDto {
    let overlay_cfg = cfg.overlay.clone();
    let main_uids = watcher.get_main_account_uids();

    let today_records: Vec<BattleRecord> = watcher
        .get_today_vault_records(overlay_cfg.filter)
        .into_iter()
        .filter(|r| r.battle_type != "fort_combat" && matches_account_filter(r, &main_uids, selected_account))
        .collect();

    let recent_source: Vec<BattleRecord> = if !today_records.is_empty() {
        today_records.clone()
    } else {
        watcher
            .get_latest_vault_records(overlay_cfg.filter, 50)
            .into_iter()
            .filter(|r| r.battle_type != "fort_combat" && matches_account_filter(r, &main_uids, selected_account))
            .collect()
    };

    let recent = crate::analyzer::get_latest_records(&recent_source, 5);
    let lang = cfg.language;

    let mut motte = 0;
    let mut fort = 0;
    let mut barb = 0;
    let mut gather = 0;
    let mut pvp = 0;

    for r in today_records.iter() {
        match r.battle_type.as_str() {
            "motte" => motte += 1,
            "fort" => fort += 1,
            "barbarian" => barb += 1,
            "gathering" => gather += 1,
            "pvp" => pvp += 1,
            _ => {}
        }
    }

    let today_pvp_records: Vec<BattleRecord> = watcher
        .get_today_vault_records(FilterMode::PvP)
        .into_iter()
        .filter(|r| matches_account_filter(r, &main_uids, selected_account))
        .collect();
    if pvp == 0 {
        pvp = today_pvp_records.len();
    }

    let pvp_source: Vec<BattleRecord> = if !today_pvp_records.is_empty() {
        today_pvp_records
    } else if overlay_cfg.filter == FilterMode::PvP {
        watcher
            .get_latest_vault_records(FilterMode::PvP, 50)
            .into_iter()
            .filter(|r| matches_account_filter(r, &main_uids, selected_account))
            .collect()
    } else {
        Vec::new()
    };

    let troop_trades: Vec<TroopTradeSummaryDto> = crate::analyzer::aggregate_troop_sessions(&pvp_source)
        .into_iter()
        .map(|s| TroopTradeSummaryDto {
            troop_id: if !s.session_key.is_empty() {
                format!("{}_{}", s.troop_key(), s.session_key)
            } else {
                s.troop_key()
            },
            display_pair_name: s.display_pair_name(),
            primary_commander_id: s.primary_commander_id,
            primary_commander_name: s.primary_commander_name.clone(),
            secondary_commander_id: s.secondary_commander_id,
            secondary_commander_name: s.secondary_commander_name.clone(),
            primary_is_expertised: s.primary_is_expertised,
            secondary_is_expertised: s.secondary_is_expertised,
            combat_type: s.combat_type.clone(),
            kills_dealt: s.kills_dealt(),
            kills_taken: s.kills_taken(),
            kp_gained: s.kp_gained,
            kp_lost: s.kp_lost,
            trade_ratio_pct: s.trade_ratio_pct(),
            battle_count: s.battle_count,
            is_death: s.is_death,
            last_time_vn: s.last_time_vn.clone(),
        })
        .collect();

    let last_mail_timestamp = recent.first().map(|r| r.time_vn.clone());
    let records_dto: Vec<BattleRecordDto> = recent
        .iter()
        .map(|r| BattleRecordDto::from_record(r, lang))
        .collect();

    let pinned_chips = build_pinned_chips(
        &today_records,
        &overlay_cfg.pinned_items,
        &overlay_cfg.accent_color_hex,
    );
    let rok_detected = crate::overlay_tracker::find_rok_window().is_some();

    OverlayPayloadDto {
        records: records_dto,
        config: overlay_cfg,
        pinned_chips,
        troop_trades,
        today_runs: TodayRunsDto {
            motte,
            fort,
            barb,
            gather,
            pvp,
            total: motte + fort + barb + gather + pvp,
        },
        last_mail_timestamp,
        rok_window_detected: rok_detected,
        idle_secs,
    }
}

#[inline]
fn contains_case_insensitive(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_lower.is_ascii() {
        let n_bytes = needle_lower.as_bytes();
        haystack.as_bytes().windows(n_bytes.len()).any(|w| w.eq_ignore_ascii_case(n_bytes))
    } else {
        haystack.to_lowercase().contains(needle_lower)
    }
}

pub fn query_battles_from_slice(
    records: &[BattleRecord],
    lang: AppLanguage,
    search: &str,
    sort_col: Option<&str>,
    sort_dir: Option<&str>,
) -> Vec<BattleRecordDto> {
    let q = search.trim().to_lowercase();
    let mut filtered: Vec<&BattleRecord> = if q.is_empty() {
        records.iter().filter(|r| r.battle_type != "fort_combat").collect()
    } else {
        records
            .iter()
            .filter(|r| {
                if r.battle_type == "fort_combat" {
                    return false;
                }
                contains_case_insensitive(&r.target, &q)
                    || contains_case_insensitive(&r.filename, &q)
                    || contains_case_insensitive(&r.mail_id, &q)
                    || contains_case_insensitive(&r.account_id, &q)
                    || contains_case_insensitive(&r.player_name, &q)
                    || contains_case_insensitive(&r.battle_type, &q)
                    || contains_case_insensitive(&r.time_vn, &q)
                    || contains_case_insensitive(&r.display_target(lang), &q)
            })
            .collect()
    };

    let is_asc = sort_dir == Some("asc");
    match sort_col {
        Some("time") => {
            if is_asc {
                filtered.sort_by_key(|a| a.time_raw);
            } else {
                filtered.sort_by_key(|a| std::cmp::Reverse(a.time_raw));
            }
        }
        Some("type") => {
            if is_asc {
                filtered.sort_by_key(|a| &a.battle_type);
            } else {
                filtered.sort_by_key(|a| std::cmp::Reverse(&a.battle_type));
            }
        }
        Some("target") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.display_target(lang));
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.display_target(lang)));
            }
        }
        Some("damage") => {
            if is_asc {
                filtered.sort_by_key(|a| a.damage_pct);
            } else {
                filtered.sort_by_key(|a| std::cmp::Reverse(a.damage_pct));
            }
        }
        Some("tier") => {
            if is_asc {
                filtered.sort_by_key(|a| a.plunder_tier);
            } else {
                filtered.sort_by_key(|a| std::cmp::Reverse(a.plunder_tier));
            }
        }
        Some("bonus") => {
            if is_asc {
                filtered.sort_by_key(|a| a.talent_add);
            } else {
                filtered.sort_by_key(|a| std::cmp::Reverse(a.talent_add));
            }
        }
        Some("crystals") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.crystal_quantity());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.crystal_quantity()));
            }
        }
        Some("speedups") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.univ_speedup_minutes());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.univ_speedup_minutes()));
            }
        }
        Some("train_spd") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.training_speedup_minutes());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.training_speedup_minutes()));
            }
        }
        Some("heal_spd") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.heal_speedup_minutes());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.heal_speedup_minutes()));
            }
        }
        Some("resources") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.total_resource_value());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.total_resource_value()));
            }
        }
        Some("tome_exp") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.total_exp_value());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.total_exp_value()));
            }
        }
        Some("books") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.item_quantity(2, 109));
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.item_quantity(2, 109)));
            }
        }
        Some("arrows") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.item_quantity(2, 145));
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.item_quantity(2, 145)));
            }
        }
        Some("gems") => {
            if is_asc {
                filtered.sort_by_cached_key(|a| a.compute_gems());
            } else {
                filtered.sort_by_cached_key(|a| std::cmp::Reverse(a.compute_gems()));
            }
        }
        Some("kp_gained") | Some("kills") => filtered.sort_by(|a, b| {
            let ka = a.kills_dealt();
            let kb = b.kills_dealt();
            let ord = if is_asc { ka.cmp(&kb) } else { kb.cmp(&ka) };
            if ord != std::cmp::Ordering::Equal {
                ord
            } else if is_asc {
                a.kp_gained.partial_cmp(&b.kp_gained).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                b.kp_gained.partial_cmp(&a.kp_gained).unwrap_or(std::cmp::Ordering::Equal)
            }
        }),
        Some("kp_lost") | Some("casualties") => filtered.sort_by(|a, b| {
            let ka = a.kills_taken();
            let kb = b.kills_taken();
            let ord = if is_asc { ka.cmp(&kb) } else { kb.cmp(&ka) };
            if ord != std::cmp::Ordering::Equal {
                ord
            } else if is_asc {
                a.kp_lost.partial_cmp(&b.kp_lost).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                b.kp_lost.partial_cmp(&a.kp_lost).unwrap_or(std::cmp::Ordering::Equal)
            }
        }),
        Some("trade_ratio") => filtered.sort_by(|a, b| {
            let ta = a.trade_ratio_pct();
            let tb = b.trade_ratio_pct();
            if is_asc {
                ta.partial_cmp(&tb).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal)
            }
        }),
        _ => filtered.sort_by_key(|a| std::cmp::Reverse(a.time_raw)),
    }

    if filtered.len() >= 256 {
        use rayon::prelude::*;
        filtered
            .into_par_iter()
            .map(|r| BattleRecordDto::from_record(r, lang))
            .collect()
    } else {
        filtered
            .into_iter()
            .map(|r| BattleRecordDto::from_record(r, lang))
            .collect()
    }
}

pub fn classify_inventory_tab(it: &ItemStat) -> &'static str {
    match get_item_conversion(it.itype, it.sub_type) {
        ConvertedValue::Resource { .. } | ConvertedValue::Gem(_) => "Resources",
        ConvertedValue::EquipmentMaterial { .. } => "Materials",
        ConvertedValue::Speedup { .. } => "Speedups",
        ConvertedValue::Crystal => "Crystals",
        ConvertedValue::BookOfCovenant
        | ConvertedValue::ArrowOfResistance
        | ConvertedValue::Exp(_) => "Books & Arrows",
        ConvertedValue::Starlight | ConvertedValue::ApRecovery(_) | ConvertedValue::AllianceChest => {
            "Other"
        }
        ConvertedValue::Other => {
            let c_low = it.category.to_lowercase();
            let n_vi = it.name_vi.as_str();
            let n_en = it.name_en.as_str();
            if c_low.contains("pha lê")
                || c_low.contains("crystal")
                || n_vi.contains("Pha Lê")
                || n_en.contains("Crystal")
            {
                "Crystals"
            } else if c_low.contains("tăng tốc") || c_low.contains("speedup") {
                "Speedups"
            } else if c_low.contains("vật liệu") || c_low.contains("material") {
                "Materials"
            } else if c_low.contains("tài nguyên")
                || c_low.contains("resource")
                || n_vi.contains("Đá Quý")
                || n_vi.contains("Đá quý")
            {
                "Resources"
            } else if n_vi.contains("Giao Ước")
                || n_vi.contains("giao ước")
                || n_vi.contains("Ước Nguyện")
                || n_vi.contains("ước nguyện")
                || n_vi.contains("Kháng Cự")
                || n_vi.contains("kháng cự")
                || n_vi.contains("Chống Trả")
                || n_vi.contains("chống trả")
                || n_vi.contains("Tri Thức")
                || n_vi.contains("Kiến Thức")
                || n_en.contains("Covenant")
                || n_en.contains("Resistance")
                || n_en.contains("Knowledge")
            {
                "Books & Arrows"
            } else {
                "Other"
            }
        }
    }
}

pub fn query_inventory_from_stats(
    stats: &Statistics,
    lang: AppLanguage,
    search: &str,
    category: &str,
    sort_col: Option<&str>,
    sort_dir: Option<&str>,
) -> serde_json::Value {
    let res = stats.compute_resources();
    let mats = stats.compute_materials();
    let ap = stats.compute_ap();

    let mut items: Vec<&ItemStat> = stats.item_stats.values().collect();

    if category != "Tất cả" && category != "All" && !category.trim().is_empty() {
        let target_tab = match category {
            "Tài Nguyên" | "Resources" => Some("Resources"),
            "Vật Liệu" | "Materials" => Some("Materials"),
            "Tăng Tốc" | "Speedups" => Some("Speedups"),
            "Pha Lê" | "Crystals" => Some("Crystals"),
            "Sách & Tên" | "Books & Arrows" => Some("Books & Arrows"),
            "Khác" | "Other" => Some("Other"),
            _ => None,
        };
        if let Some(tab) = target_tab {
            items.retain(|it| classify_inventory_tab(it) == tab);
        }
    }

    if !search.trim().is_empty() {
        let q = search.trim().to_lowercase();
        items.retain(|it| {
            it.name_vi.to_lowercase().contains(&q)
                || it.name_en.to_lowercase().contains(&q)
                || it.display_name(lang).to_lowercase().contains(&q)
        });
    }

    let total_battles_f = stats.total_battles.max(1) as f64;
    let mut items_dto: Vec<ItemStatDto> = items
        .into_iter()
        .map(|it| {
            let icon = it.sprites.first().cloned().or_else(|| {
                if !it.pic.is_empty() {
                    Some(it.pic.clone())
                } else {
                    match (it.itype, it.sub_type) {
                        (1, 1) => Some("img_food.png".to_string()),
                        (1, 2) => Some("img_wood.png".to_string()),
                        (1, 3) => Some("img_stone.png".to_string()),
                        (1, 4) => Some("img_gold.png".to_string()),
                        (1, 5) | (1, 10) | (1, 12) | (1, 25) => Some("img_gem.png".to_string()),
                        (1, 9) => Some("img_Crystal.png".to_string()),
                        _ => None,
                    }
                }
            });
            ItemStatDto {
                itype: it.itype,
                sub_type: it.sub_type,
                name_vi: it.name_vi.clone(),
                name_en: it.name_en.clone(),
                display_name: it.display_name(lang).to_string(),
                category: it.category.clone(),
                total_quantity: it.total_quantity,
                converted_value: get_item_converted_display_for_lang(
                    it.itype,
                    it.sub_type,
                    it.total_quantity,
                    lang,
                ),
                battle_count: it.battle_count,
                drop_rate: (it.battle_count as f64 / total_battles_f) * 100.0,
                avg_per_battle: it.avg_per_battle,
                max_in_battle: it.max_in_battle,
                by_battle_type: it.by_battle_type.clone().into_iter().collect(),
                sprites: it.sprites.clone(),
                icon,
            }
        })
        .collect();

    let is_asc = sort_dir == Some("asc");
    match sort_col {
        Some("name") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.display_name.cmp(&b.display_name)
            } else {
                b.display_name.cmp(&a.display_name)
            }
        }),
        Some("category") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.category.cmp(&b.category)
            } else {
                b.category.cmp(&a.category)
            }
        }),
        Some("qty") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.total_quantity.cmp(&b.total_quantity)
            } else {
                b.total_quantity.cmp(&a.total_quantity)
            }
        }),
        Some("battles") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.battle_count.cmp(&b.battle_count)
            } else {
                b.battle_count.cmp(&a.battle_count)
            }
        }),
        Some("drop_rate") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.drop_rate
                    .partial_cmp(&b.drop_rate)
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                b.drop_rate
                    .partial_cmp(&a.drop_rate)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
        }),
        Some("avg") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.avg_per_battle
                    .partial_cmp(&b.avg_per_battle)
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                b.avg_per_battle
                    .partial_cmp(&a.avg_per_battle)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
        }),
        Some("max") => items_dto.sort_by(|a, b| {
            if is_asc {
                a.max_in_battle.cmp(&b.max_in_battle)
            } else {
                b.max_in_battle.cmp(&a.max_in_battle)
            }
        }),
        _ => items_dto.sort_by_key(|a| std::cmp::Reverse(a.total_quantity)),
    }

    let gem_packs: i64 = stats
        .item_stats
        .values()
        .filter(|it| {
            matches!(
                get_item_conversion(it.itype, it.sub_type),
                ConvertedValue::Gem(_)
            )
        })
        .map(|it| it.total_quantity)
        .sum();

    let lvl2_packs: i64 = stats
        .item_stats
        .get("2_7006")
        .map(|it| it.total_quantity)
        .unwrap_or(0);
    let (est_food, est_wood, est_stone, est_gold, est_total) =
        crate::model::calculate_lvl2_resource_pack_breakdown(lvl2_packs);

    let res_dto = ResourceSummaryDto {
        total_val: res.total_rss_val(),
        food_val: res.food_val,
        wood_val: res.wood_val,
        stone_val: res.stone_val,
        gold_val: res.gold_val,
        gem_val: stats.compute_gems(),
        food_packs: res.food_packs,
        wood_packs: res.wood_packs,
        stone_packs: res.stone_packs,
        gold_packs: res.gold_packs,
        gem_packs,
        choice_packs: res.choice_packs,
        lvl2_choice_packs: lvl2_packs,
        est_lvl2_food: est_food,
        est_lvl2_wood: est_wood,
        est_lvl2_stone: est_stone,
        est_lvl2_gold: est_gold,
        est_lvl2_total: est_total,
    };

    let mats_dto = MaterialsSummaryDto {
        leather_total: mats.leather_total_converted(),
        iron_total: mats.iron_total_converted(),
        ebony_total: mats.ebony_total_converted(),
        bone_total: mats.bone_total_converted(),
        total_normal: mats.total_normal(),
        total_advanced: mats.total_advanced(),
        total_converted: mats.total_converted_normal(),
    };

    let ap_dto = ApBottlesSummaryDto {
        ap_50: ap.ap_50,
        ap_100: ap.ap_100,
        total_bottles: ap.total_bottles(),
        total_points: ap.total_ap_points(),
    };

    serde_json::json!({
        "items": items_dto,
        "resources": res_dto,
        "materials": mats_dto,
        "apBottles": ap_dto,
    })
}

#[tauri::command]
pub fn get_initial_state(state: State<'_, TauriAppState>) -> Result<AppSnapshotDto, String> {
    reconcile_sync_worker_config(&state.sync_worker, &state.config);
    let cfg = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let is_watching = state.watcher.is_watching();
    let is_scanning = state.watcher.is_scanning();
    let vault_count = state.watcher.get_vault_total_count();

    let available_accounts: Vec<AccountSummaryDto> = state
        .watcher
        .get_accounts()
        .into_iter()
        .map(|(uid, name)| AccountSummaryDto { uid, name })
        .collect();

    let detected_accounts: Vec<AccountSummaryDto> = state
        .watcher
        .get_all_detected_accounts()
        .into_iter()
        .map(|(uid, name)| AccountSummaryDto { uid, name })
        .collect();

    let non_main_records_count = state.watcher.count_non_main_records();
    let cloud_status = get_cloud_status_for_state(&state);
    let (autostart_enabled, autostart_minimized_reg) = crate::autostart::get_autostart_status();
    let autostart_minimized = if autostart_enabled {
        autostart_minimized_reg
    } else {
        cfg.autostart_minimized
    };

    let mail_dir_str = state.watcher.get_mail_dir().to_string_lossy().to_string();

    let status_text = if is_scanning {
        match cfg.language {
            AppLanguage::Vietnamese => "Đang quét...".to_string(),
            AppLanguage::English => "Scanning...".to_string(),
        }
    } else if is_watching {
        match cfg.language {
            AppLanguage::Vietnamese => "Đang theo dõi".to_string(),
            AppLanguage::English => "Watching".to_string(),
        }
    } else {
        match cfg.language {
            AppLanguage::Vietnamese => "Đã tạm dừng".to_string(),
            AppLanguage::English => "Paused".to_string(),
        }
    };

    Ok(AppSnapshotDto {
        version: env!("CARGO_PKG_VERSION").to_string(),
        mail_dir: mail_dir_str,
        mode: *state.selected_mode.lock().unwrap_or_else(|e| e.into_inner()),
        date_preset: *state
            .selected_date_preset
            .lock()
            .unwrap_or_else(|e| e.into_inner()),
        date_from: state
            .date_from
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone(),
        date_to: state
            .date_to
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone(),
        account_uid: state.selected_account_clone(),
        available_accounts,
        detected_accounts,
        non_main_records_count,
        main_account_uids: cfg.main_account_uids.clone(),
        ignore_non_main_reports: cfg.ignore_non_main_reports,
        theme: cfg.theme,
        language: cfg.language,
        speedup_unit: *state.speedup_unit.lock().unwrap_or_else(|e| e.into_inner()),
        close_behavior: cfg.close_behavior,
        is_watching,
        is_scanning,
        watcher_status_text: status_text,
        vault_count,
        auto_scan: cfg.auto_scan,
        autostart: autostart_enabled,
        autostart_minimized,
        overlay_config: cfg.overlay.clone(),
        cloud_status,
        healing_speed_bonus: cfg.healing_speed_bonus,
        alliance_helps_count: cfg.alliance_helps_count,
        vip_level: cfg.vip_level,
    })
}

#[tauri::command]
pub fn get_dashboard_data(state: State<'_, TauriAppState>) -> Result<DashboardDto, String> {
    let stats = state.watcher.get_stats();
    let active_records = state.watcher.get_active_records();
    let lang = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .language;

    let mut motte_count = 0usize;
    let mut fort_count = 0usize;
    let mut barb_count = 0usize;
    let mut gathering_count = 0usize;

    for r in active_records.iter() {
        match r.battle_type.as_str() {
            "motte" => motte_count += 1,
            "fort" => fort_count += 1,
            "barbarian" => barb_count += 1,
            "gathering" => gathering_count += 1,
            _ => {}
        }
    }

    let ap_econ = state
        .watcher
        .with_vault_records(|vault| compute_ap_economics(&active_records, vault));

    let (train_spd, heal_spd, univ_spd) = stats.compute_speedups_by_category();
    let total_spd = train_spd + heal_spd + univ_spd;
    let crystals = stats.compute_crystals();
    let avg_crystals = if stats.total_battles > 0 {
        crystals as f64 / stats.total_battles as f64
    } else {
        0.0
    };

    let res = stats.compute_resources();

    let mut sorted_items: Vec<_> = stats.item_stats.values().collect();
    sorted_items.sort_by_key(|a| std::cmp::Reverse(a.total_quantity));

    let total_battles_f = stats.total_battles.max(1) as f64;
    let top_items = sorted_items
        .into_iter()
        .take(15)
        .map(|it| {
            let icon = it.sprites.first().cloned().or_else(|| {
                if !it.pic.is_empty() {
                    Some(it.pic.clone())
                } else {
                    match (it.itype, it.sub_type) {
                        (1, 1) => Some("img_food.png".to_string()),
                        (1, 2) => Some("img_wood.png".to_string()),
                        (1, 3) => Some("img_stone.png".to_string()),
                        (1, 4) => Some("img_gold.png".to_string()),
                        (1, 5) | (1, 10) | (1, 12) | (1, 25) => Some("img_gem.png".to_string()),
                        (1, 9) => Some("img_Crystal.png".to_string()),
                        _ => None,
                    }
                }
            });
            ItemStatDto {
                itype: it.itype,
                sub_type: it.sub_type,
                name_vi: it.name_vi.clone(),
                name_en: it.name_en.clone(),
                display_name: it.display_name(lang).to_string(),
                category: it.category.clone(),
                total_quantity: it.total_quantity,
                converted_value: get_item_converted_display_for_lang(
                    it.itype,
                    it.sub_type,
                    it.total_quantity,
                    lang,
                ),
                battle_count: it.battle_count,
                drop_rate: (it.battle_count as f64 / total_battles_f) * 100.0,
                avg_per_battle: it.avg_per_battle,
                max_in_battle: it.max_in_battle,
                by_battle_type: it.by_battle_type.clone().into_iter().collect(),
                sprites: it.sprites.clone(),
                icon,
            }
        })
        .collect();

    let (bonus, helps, vip) = {
        let cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        (cfg.healing_speed_bonus, cfg.alliance_helps_count, cfg.vip_level)
    };
    let current_mode = state.watcher.get_mode();
    let is_single_day = state.watcher.is_single_day_filter();
    let (pvp_stats, pvp_count, healing_summary) = state
        .watcher
        .compute_pvp_and_healing_summaries(current_mode, is_single_day, bonus, helps, vip);
    let pvp_stats_dto = PvpDashboardDto::from_stats(pvp_stats);

    let latest_raw = crate::analyzer::get_latest_records(&active_records, 5);
    let latest_battles = latest_raw
        .iter()
        .map(|r| BattleRecordDto::from_record_with_healing(r, lang, bonus, helps, vip))
        .collect();

    let lvl2_packs: i64 = stats
        .item_stats
        .get("2_7006")
        .map(|it| it.total_quantity)
        .unwrap_or(0);
    let (_, _, _, _, est_lvl2_total_rss) =
        crate::model::calculate_lvl2_resource_pack_breakdown(lvl2_packs);

    let gathering_summary = GatheringSummaryDto {
        food: res.food_val,
        wood: res.wood_val,
        stone: res.stone_val,
        gold: res.gold_val,
        gems: stats.compute_gems(),
        total_rss: res.total_rss_val(),
    };

    Ok(DashboardDto {
        total_battles: stats.total_battles,
        total_crystals: crystals,
        avg_crystals,
        speedup_total_mins: total_spd,
        speedup_univ_mins: univ_spd,
        speedup_train_mins: train_spd,
        speedup_heal_mins: heal_spd,
        total_resources: res.total_rss_val(),
        est_lvl2_total_rss,
        lvl2_choice_packs: lvl2_packs,
        motte_count,
        fort_count,
        barb_count,
        gathering_count,
        pvp_count,
        ap_economics: ap_econ,
        top_items,
        latest_battles,
        pvp_stats: Some(pvp_stats_dto),
        healing_summary: Some(HealingSummaryDto::from(healing_summary)),
        gathering_summary: Some(gathering_summary),
    })
}

#[tauri::command]
pub async fn query_battles(
    state: State<'_, TauriAppState>,
    search: String,
    sort_col: Option<String>,
    sort_dir: Option<String>,
) -> Result<Vec<BattleRecordDto>, String> {
    let active_records = state.watcher.get_active_records();
    let lang = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .language;

    tauri::async_runtime::spawn_blocking(move || {
        query_battles_from_slice(
            &active_records,
            lang,
            &search,
            sort_col.as_deref(),
            sort_dir.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("Query battles task failed: {e}"))
}

#[tauri::command]
pub fn query_inventory(
    state: State<'_, TauriAppState>,
    search: String,
    category: String,
    sort_col: Option<String>,
    sort_dir: Option<String>,
) -> Result<serde_json::Value, String> {
    let stats = state.watcher.get_stats();
    let lang = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .language;

    Ok(query_inventory_from_stats(
        &stats,
        lang,
        &search,
        &category,
        sort_col.as_deref(),
        sort_dir.as_deref(),
    ))
}

#[tauri::command]
pub fn get_overlay_state(state: State<'_, TauriAppState>) -> Result<OverlayPayloadDto, String> {
    let cfg = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let sel_acc = state.selected_account_clone();
    Ok(get_overlay_payload_internal(
        &state.watcher,
        &cfg,
        sel_acc.as_deref(),
        state.idle_secs(),
    ))
}

#[tauri::command]
pub fn get_cloud_status(state: State<'_, TauriAppState>) -> Result<CloudStatusDto, String> {
    Ok(get_cloud_status_for_state(&state))
}

