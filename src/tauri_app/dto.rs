use serde::{Deserialize, Serialize};
use crate::analyzer::ApEconomics;
use crate::model::{
    get_item_conversion, get_item_converted_display_for_lang, AppLanguage, AppTheme, BattleRecord,
    CloseBehavior, ConvertedValue, DateFilterPreset, FilterMode, OverlayConfig, OverlayDisplayMode,
    OverlayFadeStyle, PinnedItemKey, SpeedupUnit,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummaryDto {
    pub uid: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudStatusDto {
    pub logged_in: bool,
    pub email: Option<String>,
    pub last_sync_time: Option<String>,
    pub pending_count: usize,
    pub is_syncing: bool,
    pub is_restoring: bool,
    pub sync_error: Option<String>,
    pub auto_sync: bool,
    pub backup_interval_minutes: u32,
    pub backup_on_exit: bool,
    pub stay_login: bool,
    pub login_in_progress: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSnapshotDto {
    pub version: String,
    pub mail_dir: String,
    pub mode: FilterMode,
    pub date_preset: DateFilterPreset,
    pub date_from: String,
    pub date_to: String,
    pub account_uid: Option<String>,
    pub available_accounts: Vec<AccountSummaryDto>,
    pub detected_accounts: Vec<AccountSummaryDto>,
    pub non_main_records_count: usize,
    pub main_account_uids: Vec<String>,
    pub ignore_non_main_reports: bool,
    pub theme: AppTheme,
    pub language: AppLanguage,
    pub speedup_unit: SpeedupUnit,
    pub close_behavior: CloseBehavior,
    pub is_watching: bool,
    pub is_scanning: bool,
    pub watcher_status_text: String,
    pub vault_count: usize,
    pub auto_scan: bool,
    pub autostart: bool,
    pub autostart_minimized: bool,
    pub overlay_config: OverlayConfig,
    pub cloud_status: CloudStatusDto,
    #[serde(default)]
    pub healing_speed_bonus: f64,
    #[serde(default)]
    pub alliance_helps_count: u32,
    #[serde(default)]
    pub vip_level: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootItemDto {
    pub name_vi: String,
    pub name_en: String,
    pub display_name: String,
    pub category: String,
    pub itype: u32,
    pub sub_type: u32,
    pub value: i64,
    pub converted_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sprites: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BattleRecordDto {
    pub id: String,
    pub file_name: String,
    pub time_raw: i64,
    pub time_vn: String,
    pub time_utc: String,
    pub target: String,
    pub target_level: String,
    pub battle_type: String,
    pub damage_pct: i32,
    pub plunder_tier: i32,
    pub talent_add: i64,
    pub pos_x: i32,
    pub pos_y: i32,
    pub account_uid: String,
    pub account_name: String,
    pub items: Vec<LootItemDto>,
    pub display_target: Option<String>,
    pub crystals: Option<i64>,
    pub speedup_univ_mins: Option<i64>,
    pub speedup_train_mins: Option<i64>,
    pub speedup_heal_mins: Option<i64>,
    pub total_rss: Option<i64>,
    pub tome_exp: Option<i64>,
    pub covenant_books: Option<i64>,
    pub arrows: Option<i64>,
    pub choice_packs: Option<i64>,
    pub gems: Option<i64>,
    pub pvp_combat_type: Option<String>,
    pub primary_commander_id: Option<u32>,
    pub primary_commander_name: Option<String>,
    pub secondary_commander_id: Option<u32>,
    pub secondary_commander_name: Option<String>,
    pub target_primary_commander_id: Option<u32>,
    pub target_primary_commander_name: Option<String>,
    pub target_secondary_commander_id: Option<u32>,
    pub target_secondary_commander_name: Option<String>,
    pub primary_is_expertised: Option<bool>,
    pub secondary_is_expertised: Option<bool>,
    pub target_primary_is_expertised: Option<bool>,
    pub target_secondary_is_expertised: Option<bool>,
    pub target_player_name: Option<String>,
    pub kills_dealt: Option<u64>,
    pub kills_taken: Option<u64>,
    pub kp_gained: Option<f64>,
    pub kp_lost: Option<f64>,
    pub trade_ratio_pct: Option<f64>,
    pub dead_dealt: Option<u64>,
    pub dead_taken: Option<u64>,
    pub severely_wounded_dealt: Option<u64>,
    pub severely_wounded_taken: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_header: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub healing_cost: Option<HealingCostDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealingCostDto {
    pub food: i64,
    pub wood: i64,
    pub stone: i64,
    pub gold: i64,
    pub total_rss: i64,
    pub base_speedup_seconds: u64,
    pub buffed_speedup_seconds: u64,
    pub final_speedup_seconds: u64,
    pub troop_tier: String,
    pub troop_type: String,
    pub severely_wounded: u64,
    pub t4_count: u64,
    pub t5_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealingSummaryDto {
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

impl From<crate::analyzer::HealingSummary> for HealingSummaryDto {
    fn from(s: crate::analyzer::HealingSummary) -> Self {
        Self {
            total_severely_wounded: s.total_severely_wounded,
            t4_count: s.t4_count,
            t5_count: s.t5_count,
            food_needed: s.food_needed,
            wood_needed: s.wood_needed,
            stone_needed: s.stone_needed,
            gold_needed: s.gold_needed,
            total_rss_needed: s.total_rss_needed,
            base_speedup_seconds: s.base_speedup_seconds,
            buffed_speedup_seconds: s.buffed_speedup_seconds,
            final_speedup_seconds: s.final_speedup_seconds,
            healing_speed_bonus: s.healing_speed_bonus,
            alliance_helps_count: s.alliance_helps_count,
            vip_level: s.vip_level,
            vip_discount_pct: s.vip_discount_pct,
            farmed_heal_speedup_seconds: s.farmed_heal_speedup_seconds,
            farmed_univ_speedup_seconds: s.farmed_univ_speedup_seconds,
            total_farmed_speedup_seconds: s.total_farmed_speedup_seconds,
            speedup_coverage_pct: s.speedup_coverage_pct,
            net_speedup_seconds: s.net_speedup_seconds,
            farmed_food: s.farmed_food,
            farmed_wood: s.farmed_wood,
            farmed_stone: s.farmed_stone,
            farmed_gold: s.farmed_gold,
            farmed_total_rss: s.farmed_total_rss,
            net_food: s.net_food,
            net_wood: s.net_wood,
            net_stone: s.net_stone,
            net_gold: s.net_gold,
            rss_coverage_pct: s.rss_coverage_pct,
        }
    }
}

impl BattleRecordDto {
    pub fn from_record(r: &BattleRecord, lang: AppLanguage) -> Self {
        Self::from_record_with_healing(r, lang, 0.85, 30, 0)
    }

    pub fn from_record_with_healing(
        r: &BattleRecord,
        lang: AppLanguage,
        healing_speed_bonus: f64,
        help_count: u32,
        vip_level: u32,
    ) -> Self {
        let (
            cry,
            univ_mins,
            train_mins,
            heal_mins,
            total_rss,
            choice_packs,
            tome_exp,
            books,
            arrows,
            gems,
            items_dto,
        ) = if r.items.is_empty() {
            let rss_breakdown = r.total_resources_breakdown();
            (
                r.crystal_quantity(),
                r.univ_speedup_minutes(),
                r.training_speedup_minutes(),
                r.heal_speedup_minutes(),
                rss_breakdown.total_rss_val(),
                rss_breakdown.choice_packs,
                r.total_exp_value(),
                r.item_quantity(2, 109),
                r.item_quantity(2, 145),
                r.compute_gems(),
                Vec::new(),
            )
        } else {
            let mut cry = 0i64;
            let mut univ_mins = 0i64;
            let mut train_mins = 0i64;
            let mut heal_mins = 0i64;
            let mut food_val = 0i64;
            let mut wood_val = 0i64;
            let mut stone_val = 0i64;
            let mut gold_val = 0i64;
            let mut choice_val = 0i64;
            let mut choice_packs = 0i64;
            let mut tome_exp = 0i64;
            let mut books = 0i64;
            let mut arrows = 0i64;
            let mut gems = 0i64;

            let items_dto: Vec<LootItemDto> = r
                .items
                .iter()
                .map(|it| {
                    if (it.itype == 1 && it.sub_type == 9)
                        || it.name_vi.contains("Pha Lê")
                        || it.name_en.contains("Crystal")
                    {
                        cry += it.value;
                    }
                    if it.itype == 2 && it.sub_type == 109 {
                        books += it.value;
                    } else if it.itype == 2 && it.sub_type == 145 {
                        arrows += it.value;
                    }
                    let conv = get_item_conversion(it.itype, it.sub_type);
                    match conv {
                        ConvertedValue::Speedup { category: "Đa Năng", minutes } => {
                            univ_mins += it.value * minutes;
                        }
                        ConvertedValue::Speedup { category: "Huấn Luyện", minutes } => {
                            train_mins += it.value * minutes;
                        }
                        ConvertedValue::Speedup { category: "Chữa Lành", minutes } => {
                            heal_mins += it.value * minutes;
                        }
                        ConvertedValue::Resource { kind, multiplier } => {
                            let val = it.value * multiplier;
                            match kind {
                                crate::model::ResourceKind::Food => food_val += val,
                                crate::model::ResourceKind::Wood => wood_val += val,
                                crate::model::ResourceKind::Stone => stone_val += val,
                                crate::model::ResourceKind::Gold => gold_val += val,
                                crate::model::ResourceKind::ChoicePack => {
                                    choice_val += val;
                                    choice_packs += it.value;
                                }
                            }
                        }
                        ConvertedValue::Exp(mult) => tome_exp += it.value * mult,
                        ConvertedValue::Gem(mult) => gems += it.value * mult,
                        _ => {}
                    }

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
                    LootItemDto {
                        name_vi: it.name_vi.clone(),
                        name_en: it.name_en.clone(),
                        display_name: it.display_name(lang).to_string(),
                        category: it.category.clone(),
                        itype: it.itype,
                        sub_type: it.sub_type,
                        value: it.value,
                        converted_value: get_item_converted_display_for_lang(
                            it.itype,
                            it.sub_type,
                            it.value,
                            lang,
                        ),
                        icon,
                        sprites: it.sprites.clone(),
                    }
                })
                .collect();

            if cry == 0 {
                cry = r.item_totals.get("Pha Lê").copied().unwrap_or(0);
            }
            let total_rss = food_val + wood_val + stone_val + gold_val + choice_val;
            (
                cry,
                univ_mins,
                train_mins,
                heal_mins,
                total_rss,
                choice_packs,
                tome_exp,
                books,
                arrows,
                gems,
                items_dto,
            )
        };

        Self {
            id: r.mail_id.clone(),
            file_name: r.filename.clone(),
            time_raw: r.time_raw,
            time_vn: r.time_vn.clone(),
            time_utc: r.time_utc.clone(),
            target: r.target.clone(),
            target_level: r.target_level.clone(),
            battle_type: r.battle_type.clone(),
            damage_pct: r.damage_pct,
            plunder_tier: r.plunder_tier,
            talent_add: r.talent_add,
            pos_x: r.pos_x,
            pos_y: r.pos_y,
            account_uid: r.account_id.clone(),
            account_name: r.player_name.clone(),
            items: items_dto,
            display_target: Some(r.display_target(lang)),
            crystals: (cry > 0).then_some(cry),
            speedup_univ_mins: (univ_mins > 0).then_some(univ_mins),
            speedup_train_mins: (train_mins > 0).then_some(train_mins),
            speedup_heal_mins: (heal_mins > 0).then_some(heal_mins),
            total_rss: (total_rss > 0).then_some(total_rss),
            tome_exp: (tome_exp > 0).then_some(tome_exp),
            covenant_books: (books > 0).then_some(books),
            arrows: (arrows > 0).then_some(arrows),
            choice_packs: (choice_packs > 0).then_some(choice_packs),
            gems: (gems > 0).then_some(gems),
            pvp_combat_type: (!r.pvp_combat_type.is_empty()).then(|| r.pvp_combat_type.clone()),
            primary_commander_id: (r.primary_commander_id > 0).then_some(r.primary_commander_id),
            primary_commander_name: if r.primary_commander_id > 0 {
                Some(crate::classifier::get_commander_name(r.primary_commander_id))
            } else {
                (!r.primary_commander_name.is_empty()).then(|| r.primary_commander_name.clone())
            },
            secondary_commander_id: (r.secondary_commander_id > 0).then_some(r.secondary_commander_id),
            secondary_commander_name: if r.secondary_commander_id > 0 {
                Some(crate::classifier::get_commander_name(r.secondary_commander_id))
            } else {
                (!r.secondary_commander_name.is_empty()).then(|| r.secondary_commander_name.clone())
            },
            target_primary_commander_id: (r.target_primary_commander_id > 0).then_some(r.target_primary_commander_id),
            target_primary_commander_name: if r.target_primary_commander_id > 0 {
                Some(crate::classifier::get_commander_name(r.target_primary_commander_id))
            } else {
                (!r.target_primary_commander_name.is_empty()).then(|| r.target_primary_commander_name.clone())
            },
            target_secondary_commander_id: (r.target_secondary_commander_id > 0).then_some(r.target_secondary_commander_id),
            target_secondary_commander_name: if r.target_secondary_commander_id > 0 {
                Some(crate::classifier::get_commander_name(r.target_secondary_commander_id))
            } else {
                (!r.target_secondary_commander_name.is_empty()).then(|| r.target_secondary_commander_name.clone())
            },
            primary_is_expertised: (r.battle_type == "pvp").then_some(r.primary_is_expertised),
            secondary_is_expertised: (r.battle_type == "pvp").then_some(r.secondary_is_expertised),
            target_primary_is_expertised: (r.battle_type == "pvp").then_some(r.target_primary_is_expertised),
            target_secondary_is_expertised: (r.battle_type == "pvp").then_some(r.target_secondary_is_expertised),
            target_player_name: (!r.target_player_name.is_empty()).then(|| r.target_player_name.clone()),
            kills_dealt: (r.kills_dealt() > 0 || r.battle_type == "pvp").then_some(r.kills_dealt()),
            kills_taken: (r.kills_taken() > 0 || r.battle_type == "pvp").then_some(r.kills_taken()),
            kp_gained: (r.kp_gained > 0.0 || r.battle_type == "pvp").then_some(r.kp_gained),
            kp_lost: (r.kp_lost > 0.0 || r.battle_type == "pvp").then_some(r.kp_lost),
            trade_ratio_pct: (r.battle_type == "pvp").then(|| r.trade_ratio_pct()),
            dead_dealt: (r.dead_dealt > 0).then_some(r.dead_dealt),
            dead_taken: (r.dead_taken > 0).then_some(r.dead_taken),
            severely_wounded_dealt: (r.severely_wounded_dealt > 0).then_some(r.severely_wounded_dealt),
            severely_wounded_taken: (r.severely_wounded_taken > 0).then_some(r.severely_wounded_taken),
            raw_header: if r.raw_header.is_empty() { None } else { Some(r.raw_header.clone()) },
            healing_cost: if r.severely_wounded_taken > 0 {
                let (t4, t5) = r.troop_tier_breakdown();
                let unit_type = r.inferred_troop_unit_type();
                let cost = r.compute_healing_cost(healing_speed_bonus, help_count, vip_level);
                let tier_str = if t5 > 0 && t4 > 0 {
                    format!("T4: {} / T5: {}", t4, t5)
                } else if t5 > 0 {
                    "T5".to_string()
                } else {
                    "T4".to_string()
                };
                let type_str = match unit_type {
                    crate::model::TroopUnitType::Infantry => "Infantry".to_string(),
                    crate::model::TroopUnitType::Cavalry => "Cavalry".to_string(),
                    crate::model::TroopUnitType::Archer => "Archer".to_string(),
                    crate::model::TroopUnitType::Siege => "Siege".to_string(),
                };
                Some(HealingCostDto {
                    food: cost.food,
                    wood: cost.wood,
                    stone: cost.stone,
                    gold: cost.gold,
                    total_rss: cost.food + cost.wood + cost.stone + cost.gold,
                    base_speedup_seconds: cost.base_healing_time_secs.round() as u64,
                    buffed_speedup_seconds: cost.buffed_healing_time_secs.round() as u64,
                    final_speedup_seconds: cost.final_healing_time_secs.round() as u64,
                    troop_tier: tier_str,
                    troop_type: type_str,
                    severely_wounded: r.severely_wounded_taken,
                    t4_count: t4,
                    t5_count: t5,
                })
            } else {
                None
            },
        }
    }
}

pub fn localize_item_stat_name(
    itype: u32,
    sub_type: u32,
    name_vi: &str,
    name_en: &str,
    lang: AppLanguage,
) -> String {
    match lang {
        AppLanguage::Vietnamese => name_vi.to_string(),
        AppLanguage::English => {
            let trimmed = name_en.trim();
            let effective = if !trimmed.is_empty() {
                trimmed
            } else {
                name_vi.trim()
            };
            match effective {
                "Thực phẩm" => "Food".to_string(),
                "Gỗ" => "Wood".to_string(),
                "Đá" => "Stone".to_string(),
                "Vàng" => "Gold".to_string(),
                "Đá quý" => "Gems".to_string(),
                "Tài nguyên khác" => "Other Resources".to_string(),
                other => {
                    if other == name_vi.trim() && itype == 1 {
                        match sub_type {
                            1 => "Food".to_string(),
                            2 => "Wood".to_string(),
                            3 => "Stone".to_string(),
                            4 => "Gold".to_string(),
                            5 => "Gems".to_string(),
                            9 => "Crystals".to_string(),
                            _ => other.to_string(),
                        }
                    } else {
                        other.to_string()
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemStatDto {
    pub itype: u32,
    pub sub_type: u32,
    pub name_vi: String,
    pub name_en: String,
    pub display_name: String,
    pub category: String,
    pub total_quantity: i64,
    pub converted_value: Option<String>,
    pub battle_count: usize,
    pub drop_rate: f64,
    pub avg_per_battle: f64,
    pub max_in_battle: i64,
    pub by_battle_type: std::collections::BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sprites: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSummaryDto {
    pub total_val: i64,
    pub food_val: i64,
    pub wood_val: i64,
    pub stone_val: i64,
    pub gold_val: i64,
    pub gem_val: i64,
    pub food_packs: i64,
    pub wood_packs: i64,
    pub stone_packs: i64,
    pub gold_packs: i64,
    pub gem_packs: i64,
    pub choice_packs: i64,
    #[serde(default)]
    pub lvl2_choice_packs: i64,
    #[serde(default)]
    pub est_lvl2_food: i64,
    #[serde(default)]
    pub est_lvl2_wood: i64,
    #[serde(default)]
    pub est_lvl2_stone: i64,
    #[serde(default)]
    pub est_lvl2_gold: i64,
    #[serde(default)]
    pub est_lvl2_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialsSummaryDto {
    pub leather_total: i64,
    pub iron_total: i64,
    pub ebony_total: i64,
    pub bone_total: i64,
    pub total_normal: i64,
    pub total_advanced: i64,
    pub total_converted: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApBottlesSummaryDto {
    pub ap_50: i64,
    pub ap_100: i64,
    pub total_bottles: i64,
    pub total_points: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GatheringSummaryDto {
    pub food: i64,
    pub wood: i64,
    pub stone: i64,
    pub gold: i64,
    pub gems: i64,
    pub total_rss: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardDto {
    pub total_battles: usize,
    pub total_crystals: i64,
    pub avg_crystals: f64,
    pub speedup_total_mins: i64,
    pub speedup_univ_mins: i64,
    pub speedup_train_mins: i64,
    pub speedup_heal_mins: i64,
    pub total_resources: i64,
    #[serde(default)]
    pub est_lvl2_total_rss: i64,
    #[serde(default)]
    pub lvl2_choice_packs: i64,
    pub motte_count: usize,
    pub fort_count: usize,
    pub barb_count: usize,
    pub gathering_count: usize,
    #[serde(default)]
    pub pvp_count: usize,
    pub ap_economics: ApEconomics,
    pub top_items: Vec<ItemStatDto>,
    pub latest_battles: Vec<BattleRecordDto>,
    #[serde(default)]
    pub pvp_stats: Option<PvpDashboardDto>,
    #[serde(default)]
    pub healing_summary: Option<HealingSummaryDto>,
    #[serde(default)]
    pub gathering_summary: Option<GatheringSummaryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PvpTimelinePointDto {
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PvpDashboardDto {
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
    pub top_march: Option<TroopTradeSummaryDto>,
    pub timeline: Vec<PvpTimelinePointDto>,
    pub is_hourly: bool,
}

impl PvpDashboardDto {
    pub fn from_stats(stats: crate::analyzer::PvpDashboardStats) -> Self {
        let top_march = stats.top_march.map(|s| TroopTradeSummaryDto {
            troop_id: s.troop_key(),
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
        });

        let timeline = stats.timeline.into_iter().map(|p| PvpTimelinePointDto {
            label: p.label,
            timestamp: p.timestamp,
            kills_dealt: p.kills_dealt,
            kills_taken: p.kills_taken,
            kills_t4_dealt: p.kills_t4_dealt,
            kills_t5_dealt: p.kills_t5_dealt,
            kills_t4_taken: p.kills_t4_taken,
            kills_t5_taken: p.kills_t5_taken,
            kp_gained: p.kp_gained,
            kp_lost: p.kp_lost,
            trade_ratio_pct: p.trade_ratio_pct,
            battle_count: p.battle_count,
        }).collect();

        Self {
            total_battles: stats.total_battles,
            kills_dealt: stats.kills_dealt,
            kills_taken: stats.kills_taken,
            kills_t4_dealt: stats.kills_t4_dealt,
            kills_t5_dealt: stats.kills_t5_dealt,
            kills_t4_taken: stats.kills_t4_taken,
            kills_t5_taken: stats.kills_t5_taken,
            kp_gained: stats.kp_gained,
            kp_lost: stats.kp_lost,
            trade_ratio_pct: stats.trade_ratio_pct,
            top_march,
            timeline,
            is_hourly: stats.is_hourly,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedChipDto {
    pub id: String,
    pub label: String,
    pub display_val: String,
    pub color_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodayRunsDto {
    pub motte: usize,
    pub fort: usize,
    pub barb: usize,
    pub gather: usize,
    #[serde(default)]
    pub pvp: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TroopTradeSummaryDto {
    pub troop_id: String,
    pub display_pair_name: String,
    pub primary_commander_id: u32,
    pub primary_commander_name: String,
    pub secondary_commander_id: u32,
    pub secondary_commander_name: String,
    pub primary_is_expertised: bool,
    pub secondary_is_expertised: bool,
    #[serde(default = "default_dto_combat_type")]
    pub combat_type: String,
    pub kills_dealt: u64,
    pub kills_taken: u64,
    pub kp_gained: f64,
    pub kp_lost: f64,
    pub trade_ratio_pct: f64,
    pub battle_count: usize,
    #[serde(default)]
    pub is_death: bool,
    #[serde(default)]
    pub last_time_vn: String,
}

fn default_dto_combat_type() -> String {
    "open-field".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayPayloadDto {
    pub records: Vec<BattleRecordDto>,
    pub config: OverlayConfig,
    pub pinned_chips: Vec<PinnedChipDto>,
    #[serde(default)]
    pub troop_trades: Vec<TroopTradeSummaryDto>,
    pub today_runs: TodayRunsDto,
    pub last_mail_timestamp: Option<String>,
    pub rok_window_detected: bool,
    pub idle_secs: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverlayConfigUpdateDto {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub mode: Option<OverlayDisplayMode>,
    #[serde(default)]
    pub filter: Option<FilterMode>,
    #[serde(default)]
    pub opacity: Option<f32>,
    #[serde(default)]
    pub text_color_hex: Option<String>,
    #[serde(default)]
    pub accent_color_hex: Option<String>,
    #[serde(default)]
    pub offset_x: Option<f32>,
    #[serde(default)]
    pub offset_y: Option<f32>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub pinned_items: Option<Vec<PinnedItemKey>>,
    #[serde(default)]
    pub hotkey_enabled: Option<bool>,
    #[serde(default)]
    pub transparent_bg: Option<bool>,
    #[serde(default)]
    pub fade_timeout_secs: Option<u32>,
    #[serde(default)]
    pub fade_style: Option<OverlayFadeStyle>,
    #[serde(default)]
    pub fade_dim_opacity: Option<f32>,
    #[serde(default)]
    pub card_count: Option<u32>,
}
