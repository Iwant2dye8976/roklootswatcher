use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use super::{
    apply_help, calculate_hospital_cost, format_num, get_commander_name, get_commander_troop_type,
    get_npc_name_by_level, is_false, is_zero, is_zero_f64, is_zero_u32, is_zero_u64,
    resolve_troop_tier_split, AppLanguage, HospitalHealingCost, TroopTier, TroopUnitType,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDrop {
    #[serde(rename = "type")]
    pub itype: u32,
    #[serde(rename = "subType")]
    pub sub_type: u32,
    pub value: i64,
    pub pic: String,
    pub name_vi: String,
    pub name_en: String,
    pub category: String,
    pub sprites: Vec<String>,
}

impl ItemDrop {
    pub fn display_name(&self, lang: AppLanguage) -> &str {
        match lang {
            AppLanguage::English => {
                let trimmed = self.name_en.trim();
                let effective = if !trimmed.is_empty() {
                    trimmed
                } else {
                    self.name_vi.trim()
                };
                match effective {
                    "Thực phẩm" => "Food",
                    "Gỗ" => "Wood",
                    "Đá" => "Stone",
                    "Vàng" => "Gold",
                    "Đá quý" => "Gems",
                    "Tài nguyên khác" => "Other Resources",
                    other => {
                        if other == self.name_vi.trim() && self.itype == 1 {
                            match self.sub_type {
                                1 => "Food",
                                2 => "Wood",
                                3 => "Stone",
                                4 => "Gold",
                                5 => "Gems",
                                9 => "Crystals",
                                _ => other,
                            }
                        } else {
                            other
                        }
                    }
                }
            }
            AppLanguage::Vietnamese => &self.name_vi,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BattleRecord {
    pub filename: String,
    pub mail_id: String,
    pub battle_type: String,
    pub time_raw: i64,
    pub time_utc: String,
    pub time_vn: String,
    pub target: String,
    #[serde(alias = "motte_level", alias = "node_level", default)]
    pub target_level: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub talent_add: i64,
    pub pos_x: i32,
    pub pos_y: i32,
    pub damage_pct: i32,
    pub plunder_tier: i32,
    pub items: Vec<ItemDrop>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub item_totals: HashMap<String, i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pvp_combat_type: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub primary_commander_id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub primary_commander_name: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub secondary_commander_id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub secondary_commander_name: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub target_primary_commander_id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target_primary_commander_name: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub target_secondary_commander_id: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target_secondary_commander_name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub primary_is_expertised: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub secondary_is_expertised: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub target_primary_is_expertised: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub target_secondary_is_expertised: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target_player_name: String,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub kp_gained: f64,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub kp_lost: f64,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub dead_dealt: u64,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub dead_taken: u64,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub severely_wounded_dealt: u64,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub severely_wounded_taken: u64,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub power_lost: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raw_header: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pvp_troop_key: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_death: bool,
}

impl BattleRecord {
    pub fn kills_dealt(&self) -> u64 {
        self.dead_dealt + self.severely_wounded_dealt
    }

    pub fn kills_taken(&self) -> u64 {
        self.dead_taken + self.severely_wounded_taken
    }

    pub fn inferred_troop_unit_type(&self) -> TroopUnitType {
        get_commander_troop_type(self.primary_commander_id)
            .or_else(|| get_commander_troop_type(self.secondary_commander_id))
            .unwrap_or(TroopUnitType::Infantry)
    }

    pub fn troop_tier_breakdown(&self) -> (u64, u64) {
        resolve_troop_tier_split(self.severely_wounded_taken, self.power_lost, self.kp_lost)
    }

    pub fn compute_healing_cost(&self, healing_speed_bonus: f64, help_count: u32, vip_level: u32) -> HospitalHealingCost {
        if self.severely_wounded_taken == 0 {
            return HospitalHealingCost::default();
        }
        let (t4, t5) = self.troop_tier_breakdown();
        let unit_type = self.inferred_troop_unit_type();
        let cost_t4 = calculate_hospital_cost(t4, TroopTier::T4, unit_type, healing_speed_bonus, 0, vip_level);
        let cost_t5 = calculate_hospital_cost(t5, TroopTier::T5, unit_type, healing_speed_bonus, 0, vip_level);

        let total_wounded = t4 + t5;
        let base_healing_time_secs = (t4 * 3 + t5 * 4) as f64;
        let base_time = if total_wounded == 1 { 3.0 } else { base_healing_time_secs };
        let buffed_time = if total_wounded == 1 {
            3.0
        } else if healing_speed_bonus > 0.0 {
            base_time / (1.0 + healing_speed_bonus)
        } else {
            base_time
        };
        let capped_helps = help_count.min(30);
        let final_healing_time_secs = if capped_helps > 0 {
            if 0.01 * buffed_time < 180.0 {
                (buffed_time - (3.0 * capped_helps as f64 * 60.0)).max(0.0)
            } else {
                apply_help(capped_helps, buffed_time)
            }
        } else {
            buffed_time
        };

        HospitalHealingCost {
            food: cost_t4.food + cost_t5.food,
            wood: cost_t4.wood + cost_t5.wood,
            stone: cost_t4.stone + cost_t5.stone,
            gold: cost_t4.gold + cost_t5.gold,
            base_healing_time_secs: base_time,
            buffed_healing_time_secs: buffed_time,
            final_healing_time_secs,
        }
    }

    pub fn trade_ratio_pct(&self) -> f64 {
        let dealt = self.kills_dealt();
        let taken = self.kills_taken();
        if taken == 0 {
            if self.kp_lost > 0.0 {
                ((self.kp_gained / self.kp_lost) * 100.0 * 10.0).round() / 10.0
            } else {
                100.0
            }
        } else {
            ((dealt as f64 / taken as f64) * 100.0 * 10.0).round() / 10.0
        }
    }

    pub fn display_target(&self, lang: AppLanguage) -> String {
        if self.battle_type == "pvp" && self.primary_commander_id > 0 {
            let p = get_commander_name(self.primary_commander_id);
            let pair = if self.secondary_commander_id > 0 {
                let s = get_commander_name(self.secondary_commander_id);
                format!("{} / {}", p, s)
            } else {
                p
            };
            if let Some(idx) = self.target.rfind(" [") {
                return format!("{} [{}]", &self.target[..idx], pair);
            }
        }

        if self.battle_type == "barbarian" {
            if self.target.starts_with("Dã Man Cấp ") || self.target.starts_with("Barbarian Level ") {
                let lvl_part = self
                    .target
                    .strip_prefix("Dã Man Cấp ")
                    .or_else(|| self.target.strip_prefix("Barbarian Level "))
                    .unwrap_or_default();
                let (range_str, count_part) = if let Some((l, c)) = lvl_part.split_once(' ') {
                    (l, format!(" {}", c))
                } else {
                    (lvl_part, String::new())
                };
                if let Ok(lvl) = range_str.parse::<u32>() {
                    if let Some(name) = get_npc_name_by_level(lvl) {
                        return format!("{}{}", name, count_part);
                    }
                } else if let Some((min_s, max_s)) = range_str.split_once('-') {
                    if let (Ok(min_l), Ok(max_l)) = (min_s.parse::<u32>(), max_s.parse::<u32>()) {
                        let base = if min_l >= 41 { "English Soldiers" } else { "Barbarians" };
                        return format!("Lvl {}-{} {}{}", min_l, max_l, base, count_part);
                    }
                }
            } else if self.target == "Dã Man" || self.target == "Barbarian" {
                if let Ok(lvl) = self.target_level.parse::<u32>() {
                    if let Some(name) = get_npc_name_by_level(lvl) {
                        return name;
                    }
                }
                return "Barbarians".to_string();
            } else if !self.target.is_empty() {
                return self.target.clone();
            }
        }

        match lang {
            AppLanguage::Vietnamese => self.target.clone(),
            AppLanguage::English => {
                let mut res = self.target.clone();
                if res.starts_with("Pháo Đài Cấp ") {
                    res = res.replacen("Pháo Đài Cấp ", "Barbarian Fort Level ", 1);
                } else if res == "Pháo Đài Dã Man" {
                    res = "Barbarian Fort".to_string();
                } else if res.starts_with("Dã Man Cấp ") {
                    res = res.replacen("Dã Man Cấp ", "Barbarian Level ", 1);
                } else if res == "Dã Man" {
                    res = "Barbarian".to_string();
                } else if res.starts_with("Mỏ Thu Thập Cấp ") {
                    res = res.replacen("Mỏ Thu Thập Cấp ", "Resource Tile Level ", 1);
                } else if res == "Mỏ Thu Thập" {
                    res = "Resource Tile".to_string();
                } else if res.starts_with("Mỏ Đá quý Cấp ") {
                    res = res.replacen("Mỏ Đá quý Cấp ", "Gem Deposit Level ", 1);
                } else if res.starts_with("Mỏ Đá quý ") {
                    res = res.replacen("Mỏ Đá quý ", "Gem Deposit ", 1);
                } else if res == "Mỏ Đá quý" {
                    res = "Gem Deposit".to_string();
                } else if res.starts_with("Mỏ Đá Cấp ") {
                    res = res.replacen("Mỏ Đá Cấp ", "Stone Deposit Level ", 1);
                } else if res.starts_with("Mỏ Đá ") {
                    res = res.replacen("Mỏ Đá ", "Stone Deposit ", 1);
                } else if res == "Mỏ Đá" {
                    res = "Stone Deposit".to_string();
                } else if res.starts_with("Mỏ Thực phẩm Cấp ") {
                    res = res.replacen("Mỏ Thực phẩm Cấp ", "Cropland Level ", 1);
                } else if res.starts_with("Mỏ Thực phẩm ") {
                    res = res.replacen("Mỏ Thực phẩm ", "Cropland ", 1);
                } else if res == "Mỏ Thực phẩm" {
                    res = "Cropland".to_string();
                } else if res.starts_with("Mỏ Gỗ Cấp ") {
                    res = res.replacen("Mỏ Gỗ Cấp ", "Logging Camp Level ", 1);
                } else if res.starts_with("Mỏ Gỗ ") {
                    res = res.replacen("Mỏ Gỗ ", "Logging Camp ", 1);
                } else if res == "Mỏ Gỗ" {
                    res = "Logging Camp".to_string();
                } else if res.starts_with("Mỏ Vàng Cấp ") {
                    res = res.replacen("Mỏ Vàng Cấp ", "Gold Deposit Level ", 1);
                } else if res.starts_with("Mỏ Vàng ") {
                    res = res.replacen("Mỏ Vàng ", "Gold Deposit ", 1);
                } else if res == "Mỏ Vàng" {
                    res = "Gold Deposit".to_string();
                } else if res.starts_with("Tiêu diệt Motte") {
                    res = res.replacen("Tiêu diệt Motte", "Motte Destroyed", 1);
                } else if res == "Phần thưởng" {
                    res = "Reward".to_string();
                } else {
                    match self.battle_type.as_str() {
                        "fort" => {
                            if !self.target_level.is_empty() {
                                res = format!("Barbarian Fort Level {}", self.target_level);
                            } else {
                                res = "Barbarian Fort".to_string();
                            }
                        }
                        "barbarian" => {
                            if !self.target_level.is_empty() {
                                res = format!("Barbarian Level {}", self.target_level);
                            } else {
                                res = "Barbarian".to_string();
                            }
                        }
                        "motte" => {
                            if !self.target_level.is_empty() {
                                res = format!("Motte {}", self.target_level);
                            } else {
                                res = "Motte".to_string();
                            }
                        }
                        _ => {}
                    }
                }

                if res.contains(" tại ") {
                    res = res.replace(" tại ", " at ");
                }
                res
            }
        }
    }
    pub fn crystal_quantity(&self) -> i64 {
        let total: i64 = self
            .items
            .iter()
            .filter(|it| (it.itype == 1 && it.sub_type == 9) || it.name_vi.contains("Pha Lê") || it.name_en.contains("Crystal"))
            .map(|it| it.value)
            .sum();

        if total > 0 {
            total
        } else {
            self.item_totals.get("Pha Lê").copied().unwrap_or(0)
        }
    }

    pub fn item_quantity(&self, itype: u32, sub_type: u32) -> i64 {
        let sum: i64 = self
            .items
            .iter()
            .filter(|it| it.itype == itype && it.sub_type == sub_type)
            .map(|it| it.value)
            .sum();

        if sum > 0 {
            sum
        } else {
            match (itype, sub_type) {
                (1, 9) => self.crystal_quantity(),
                (2, 7006) => self.item_totals.get("Gói Tài Nguyên Cấp 2").copied().unwrap_or(0),
                (2, 130) => self.item_totals.get("Sách Kiến Thức Cấp 3").copied().unwrap_or(0),
                (2, 92) => self.item_totals.get("Tăng tốc chữa lành 5 phút").copied().unwrap_or(0),
                (2, 58) => self.item_totals.get("Tăng tốc 5 phút").copied().unwrap_or(0),
                (2, 9998) => self.item_totals.get("Tượng đèn sao mới").copied().unwrap_or(0),
                (2, 182) => self.item_totals.get("Khôi phục nhanh điểm hành động").copied().unwrap_or(0),
                (2, 124) => self.item_totals.get("Khôi phục điểm hành động cơ bản").copied().unwrap_or(0),
                _ => 0,
            }
        }
    }

    #[allow(dead_code)]
    pub fn compute_item_totals(&self) -> HashMap<String, i64> {
        let mut totals = HashMap::new();
        for it in &self.items {
            *totals.entry(it.name_vi.clone()).or_insert(0) += it.value;
        }
        totals
    }

    pub fn univ_speedup_minutes(&self) -> i64 {
        if !self.items.is_empty() {
            let mut total = 0;
            for it in &self.items {
                if let ConvertedValue::Speedup { category: "Đa Năng", minutes } = get_item_conversion(it.itype, it.sub_type) {
                    total += it.value * minutes;
                }
            }
            total
        } else {
            self.item_quantity(2, 34)
                + self.item_quantity(2, 58) * 5
                + self.item_quantity(2, 35) * 15
                + self.item_quantity(2, 60) * 30
                + self.item_quantity(2, 36) * 60
                + self.item_quantity(2, 37) * 180
                + self.item_quantity(2, 38) * 480
                + self.item_quantity(2, 39) * 900
                + self.item_quantity(2, 40) * 1440
                + self.item_quantity(2, 41) * 4320
        }
    }

    pub fn heal_speedup_minutes(&self) -> i64 {
        if !self.items.is_empty() {
            let mut total = 0;
            for it in &self.items {
                if let ConvertedValue::Speedup { category: "Chữa Lành", minutes } = get_item_conversion(it.itype, it.sub_type) {
                    total += it.value * minutes;
                }
            }
            total
        } else {
            self.item_quantity(2, 91)
                + self.item_quantity(2, 92) * 5
                + self.item_quantity(2, 94) * 15
                + self.item_quantity(2, 96) * 60
                + self.item_quantity(2, 97) * 180
                + self.item_quantity(2, 98) * 480
                + self.item_quantity(2, 99) * 900
        }
    }

    pub fn training_speedup_minutes(&self) -> i64 {
        if !self.items.is_empty() {
            let mut total = 0;
            for it in &self.items {
                if let ConvertedValue::Speedup { category: "Huấn Luyện", minutes } = get_item_conversion(it.itype, it.sub_type) {
                    total += it.value * minutes;
                }
            }
            total
        } else {
            self.item_quantity(2, 71)
                + self.item_quantity(2, 72) * 5
                + self.item_quantity(2, 74) * 15
                + self.item_quantity(2, 76) * 60
                + self.item_quantity(2, 77) * 180
                + self.item_quantity(2, 78) * 480
                + self.item_quantity(2, 79) * 900
        }
    }

    #[allow(dead_code)]
    pub fn total_speedup_minutes(&self) -> i64 {
        self.univ_speedup_minutes() + self.heal_speedup_minutes() + self.training_speedup_minutes()
    }

    pub fn total_resources_breakdown(&self) -> ResourceTotals {
        let mut totals = ResourceTotals::default();
        for it in &self.items {
            if let ConvertedValue::Resource { kind, multiplier } = get_item_conversion(it.itype, it.sub_type) {
                let val = it.value * multiplier;
                match kind {
                    ResourceKind::Food => {
                        totals.food_val += val;
                        totals.food_packs += it.value;
                    }
                    ResourceKind::Wood => {
                        totals.wood_val += val;
                        totals.wood_packs += it.value;
                    }
                    ResourceKind::Stone => {
                        totals.stone_val += val;
                        totals.stone_packs += it.value;
                    }
                    ResourceKind::Gold => {
                        totals.gold_val += val;
                        totals.gold_packs += it.value;
                    }
                    ResourceKind::ChoicePack => {
                        totals.choice_val += val;
                        totals.choice_packs += it.value;
                    }
                }
            }
        }
        totals
    }

    pub fn total_resource_value(&self) -> i64 {
        self.total_resources_breakdown().total_rss_val()
    }

    pub fn total_exp_value(&self) -> i64 {
        let mut total = 0;
        for it in &self.items {
            if let ConvertedValue::Exp(mult) = get_item_conversion(it.itype, it.sub_type) {
                total += it.value * mult;
            }
        }
        total
    }

    pub fn materials_breakdown(&self) -> MaterialTotals {
        let mut totals = MaterialTotals::default();
        for it in &self.items {
            if it.itype == 2 {
                match it.sub_type {
                    412 => totals.leather_normal += it.value,
                    419 => totals.leather_advanced += it.value,
                    413 => totals.iron_normal += it.value,
                    420 => totals.iron_advanced += it.value,
                    417 => totals.ebony_normal += it.value,
                    424 => totals.ebony_advanced += it.value,
                    414 => totals.bone_normal += it.value,
                    421 => totals.bone_advanced += it.value,
                    428 => totals.bone_elite += it.value,
                    435 => totals.bone_epic += it.value,
                    _ => {}
                }
            }
        }
        totals
    }

    pub fn ap_breakdown(&self) -> ApTotals {
        let mut totals = ApTotals::default();
        for it in &self.items {
            if it.itype == 2 {
                match it.sub_type {
                    182 => totals.ap_50 += it.value,
                    124 => totals.ap_100 += it.value,
                    125 => totals.ap_500 += it.value,
                    126 => totals.ap_1000 += it.value,
                    _ => {}
                }
            }
        }
        totals
    }

    pub fn compute_gems(&self) -> i64 {
        let mut total = 0;
        for it in &self.items {
            if let ConvertedValue::Gem(mult) = get_item_conversion(it.itype, it.sub_type) {
                total += it.value * mult;
            }
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Food,
    Wood,
    Stone,
    Gold,
    ChoicePack,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResourceTotals {
    pub food_val: i64,
    pub food_packs: i64,
    pub wood_val: i64,
    pub wood_packs: i64,
    pub stone_val: i64,
    pub stone_packs: i64,
    pub gold_val: i64,
    pub gold_packs: i64,
    pub choice_val: i64,
    pub choice_packs: i64,
}

impl ResourceTotals {
    pub fn total_rss_val(&self) -> i64 {
        self.food_val + self.wood_val + self.stone_val + self.gold_val
    }
}

/// Calculate estimated resource breakdown from Level 2 Resource Packs (itype: 2, sub_type: 7006).
/// Pattern repeats every 4 packs:
/// Pack 1: 10,000 Food
/// Pack 2: 10,000 Wood
/// Pack 3: 7,500 Stone
/// Pack 4: 5,000 Gold
/// Returns (food, wood, stone, gold, total_rss).
pub fn calculate_lvl2_resource_pack_breakdown(count: i64) -> (i64, i64, i64, i64, i64) {
    if count <= 0 {
        return (0, 0, 0, 0, 0);
    }
    let full = count / 4;
    let rem = count % 4;

    let food = full * 10_000 + if rem >= 1 { 10_000 } else { 0 };
    let wood = full * 10_000 + if rem >= 2 { 10_000 } else { 0 };
    let stone = full * 7_500 + if rem >= 3 { 7_500 } else { 0 };
    let gold = full * 5_000;
    let total = food + wood + stone + gold;

    (food, wood, stone, gold, total)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    Leather,
    IronOre,
    Ebony,
    AnimalBone,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MaterialTotals {
    pub leather_normal: i64,
    pub leather_advanced: i64,
    pub iron_normal: i64,
    pub iron_advanced: i64,
    pub ebony_normal: i64,
    pub ebony_advanced: i64,
    pub bone_normal: i64,
    pub bone_advanced: i64,
    pub bone_elite: i64,
    pub bone_epic: i64,
}

impl MaterialTotals {
    pub fn total_normal(&self) -> i64 {
        self.leather_normal + self.iron_normal + self.ebony_normal + self.bone_normal
    }

    pub fn total_advanced(&self) -> i64 {
        self.leather_advanced + self.iron_advanced + self.ebony_advanced + self.bone_advanced
    }

    pub fn total_elite(&self) -> i64 {
        self.bone_elite
    }

    pub fn total_epic(&self) -> i64 {
        self.bone_epic
    }

    pub fn leather_total_converted(&self) -> i64 {
        self.leather_normal + self.leather_advanced * 4
    }
    pub fn iron_total_converted(&self) -> i64 {
        self.iron_normal + self.iron_advanced * 4
    }
    pub fn ebony_total_converted(&self) -> i64 {
        self.ebony_normal + self.ebony_advanced * 4
    }
    pub fn bone_total_converted(&self) -> i64 {
        self.bone_normal + self.bone_advanced * 4 + self.bone_elite * 16 + self.bone_epic * 64
    }
    pub fn total_pieces(&self) -> i64 {
        self.total_normal() + self.total_advanced() + self.total_elite() + self.total_epic()
    }
    pub fn total_converted_normal(&self) -> i64 {
        self.leather_total_converted()
            + self.iron_total_converted()
            + self.ebony_total_converted()
            + self.bone_total_converted()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApTotals {
    pub ap_50: i64,
    pub ap_100: i64,
    pub ap_500: i64,
    pub ap_1000: i64,
}

impl ApTotals {
    pub fn total_bottles(&self) -> i64 {
        self.ap_50 + self.ap_100 + self.ap_500 + self.ap_1000
    }
    pub fn total_ap_points(&self) -> i64 {
        self.ap_50 * 50 + self.ap_100 * 100 + self.ap_500 * 500 + self.ap_1000 * 1000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertedValue {
    Resource { kind: ResourceKind, multiplier: i64 },
    Exp(i64),
    Speedup { category: &'static str, minutes: i64 },
    Gem(i64),
    Crystal,
    ArrowOfResistance,
    BookOfCovenant,
    Starlight,
    ApRecovery(i64),
    EquipmentMaterial { kind: MaterialKind, tier_mult: i64 },
    AllianceChest,
    Other,
}

pub fn get_item_conversion(itype: u32, isub: u32) -> ConvertedValue {
    if itype == 1 {
        match isub {
            1 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 1 },
            2 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 1 },
            3 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 1 },
            4 => ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 1 },
            5 => ConvertedValue::Gem(1),
            9 => ConvertedValue::Crystal,
            _ => ConvertedValue::Other,
        }
    } else if itype == 4 {
        ConvertedValue::AllianceChest
    } else if itype == 2 {
        match isub {
            141 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 1_000 },
            2 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 50_000 },
            3 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 150_000 },
            4 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 500_000 },
            5 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 1_500_000 },
            6 => ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 5_000_000 },

            142 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 1_000 },
            8 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 50_000 },
            9 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 150_000 },
            10 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 500_000 },
            11 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 1_500_000 },
            12 => ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 5_000_000 },

            143 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 750 },
            14 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 37_500 },
            15 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 112_500 },
            16 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 375_000 },
            17 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 1_125_000 },
            18 => ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 3_750_000 },

            144 => ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 500 },
            21 => ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 50_000 },
            22 => ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 200_000 },
            23 => ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 600_000 },
            24 => ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 2_000_000 },

            7003..=7009 => ConvertedValue::Resource { kind: ResourceKind::ChoicePack, multiplier: 0 },

            128 => ConvertedValue::Exp(100),
            129 => ConvertedValue::Exp(500),
            130 => ConvertedValue::Exp(1_000),
            147 => ConvertedValue::Exp(10_000),
            148 => ConvertedValue::Exp(50_000),
            149 => ConvertedValue::Exp(200_000),
            150 => ConvertedValue::Exp(500_000),

            71 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 1 },
            72 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 5 },
            74 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 15 },
            76 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 60 },
            77 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 180 },
            78 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 480 },
            79 => ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 900 },

            91 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 1 },
            92 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 5 },
            94 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 15 },
            96 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 60 },
            97 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 180 },
            98 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 480 },
            99 => ConvertedValue::Speedup { category: "Chữa Lành", minutes: 900 },

            34 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 1 },
            58 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 5 },
            35 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 15 },
            60 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 30 },
            36 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 60 },
            37 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 180 },
            38 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 480 },
            39 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 900 },
            40 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 1440 },
            41 => ConvertedValue::Speedup { category: "Đa Năng", minutes: 4320 },

            65 => ConvertedValue::Speedup { category: "Xây Dựng", minutes: 30 },
            84 => ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 15 },
            85 => ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 30 },
            86 => ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 60 },
            87 => ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 180 },
            88 => ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 480 },
            89 => ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 900 },

            26 => ConvertedValue::Gem(10),
            27 => ConvertedValue::Gem(50),
            28 => ConvertedValue::Gem(100),
            29 => ConvertedValue::Gem(200),
            30 => ConvertedValue::Gem(500),
            31 => ConvertedValue::Gem(1000),
            32 => ConvertedValue::Gem(2000),

            145 => ConvertedValue::ArrowOfResistance,
            109 => ConvertedValue::BookOfCovenant,

            9996..=10004 => ConvertedValue::Starlight,

            182 => ConvertedValue::ApRecovery(50),
            124 => ConvertedValue::ApRecovery(100),
            125 => ConvertedValue::ApRecovery(500),
            126 => ConvertedValue::ApRecovery(1000),

            412 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::Leather, tier_mult: 1 },
            419 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::Leather, tier_mult: 4 },
            413 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::IronOre, tier_mult: 1 },
            420 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::IronOre, tier_mult: 4 },
            417 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::Ebony, tier_mult: 1 },
            424 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::Ebony, tier_mult: 4 },
            414 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::AnimalBone, tier_mult: 1 },
            421 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::AnimalBone, tier_mult: 4 },
            428 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::AnimalBone, tier_mult: 16 },
            435 => ConvertedValue::EquipmentMaterial { kind: MaterialKind::AnimalBone, tier_mult: 64 },

            _ => ConvertedValue::Other,
        }
    } else {
        ConvertedValue::Other
    }
}

pub fn get_item_converted_display_for_lang(
    itype: u32,
    isub: u32,
    total_qty: i64,
    lang: AppLanguage,
) -> Option<String> {
    match get_item_conversion(itype, isub) {
        ConvertedValue::Resource { kind, multiplier } => {
            if kind == ResourceKind::ChoicePack {
                match lang {
                    AppLanguage::Vietnamese => Some(format!("{} gói", format_num(total_qty))),
                    AppLanguage::English => Some(format!("{} packs", format_num(total_qty))),
                }
            } else {
                let total = total_qty * multiplier;
                let millions = (total as f64) / 1_000_000.0;
                let kind_label = match (kind, lang) {
                    (ResourceKind::Food, AppLanguage::Vietnamese) => "Ngô",
                    (ResourceKind::Food, AppLanguage::English) => "Food",
                    (ResourceKind::Wood, AppLanguage::Vietnamese) => "Gỗ",
                    (ResourceKind::Wood, AppLanguage::English) => "Wood",
                    (ResourceKind::Stone, AppLanguage::Vietnamese) => "Đá",
                    (ResourceKind::Stone, AppLanguage::English) => "Stone",
                    (ResourceKind::Gold, AppLanguage::Vietnamese) => "Vàng",
                    (ResourceKind::Gold, AppLanguage::English) => "Gold",
                    (ResourceKind::ChoicePack, AppLanguage::Vietnamese) => "gói",
                    (ResourceKind::ChoicePack, AppLanguage::English) => "packs",
                };
                if millions >= 0.01 {
                    Some(format!("{:.2}M {}", millions, kind_label))
                } else {
                    Some(format!("{} {}", format_num(total), kind_label))
                }
            }
        }
        ConvertedValue::Exp(multiplier) => {
            let total = total_qty * multiplier;
            let millions = (total as f64) / 1_000_000.0;
            if millions >= 0.1 {
                Some(format!("{:.2}M EXP", millions))
            } else {
                Some(format!("{} EXP", format_num(total)))
            }
        }
        ConvertedValue::Speedup { minutes, .. } => {
            let total_m = total_qty * minutes;
            let hours = total_m as f64 / 60.0;
            if hours >= 1.0 {
                Some(format!("{:.1}h ({})", hours, format_num(total_m)))
            } else {
                let suffix = match lang {
                    AppLanguage::Vietnamese => "p",
                    AppLanguage::English => "m",
                };
                Some(format!("{}{}", format_num(total_m), suffix))
            }
        }
        ConvertedValue::Gem(multiplier) => {
            let total = total_qty * multiplier;
            Some(format!("{} Gems", format_num(total)))
        }
        ConvertedValue::Crystal => match lang {
            AppLanguage::Vietnamese => Some(format!("{} Pha Lê", format_num(total_qty))),
            AppLanguage::English => Some(format!("{} Crystals", format_num(total_qty))),
        },
        ConvertedValue::ArrowOfResistance => match lang {
            AppLanguage::Vietnamese => Some(format!("{} Mũi tên", format_num(total_qty))),
            AppLanguage::English => Some(format!("{} Arrows", format_num(total_qty))),
        },
        ConvertedValue::BookOfCovenant => match lang {
            AppLanguage::Vietnamese => Some(format!("{} Sách ước", format_num(total_qty))),
            AppLanguage::English => Some(format!("{} Books", format_num(total_qty))),
        },
        ConvertedValue::Starlight => match lang {
            AppLanguage::Vietnamese => Some(format!("{} Tượng", format_num(total_qty))),
            AppLanguage::English => Some(format!("{} Starlight", format_num(total_qty))),
        },
        ConvertedValue::ApRecovery(points) => match lang {
            AppLanguage::Vietnamese => Some(format!(
                "{} bình ({} AP)",
                format_num(total_qty),
                format_num(total_qty * points)
            )),
            AppLanguage::English => Some(format!(
                "{} pots ({} AP)",
                format_num(total_qty),
                format_num(total_qty * points)
            )),
        },
        ConvertedValue::EquipmentMaterial { kind, tier_mult } => {
            let label = match (kind, lang) {
                (MaterialKind::Leather, AppLanguage::Vietnamese) => "Da",
                (MaterialKind::Leather, AppLanguage::English) => "Leather",
                (MaterialKind::IronOre, AppLanguage::Vietnamese) => "Sắt",
                (MaterialKind::IronOre, AppLanguage::English) => "Iron Ore",
                (MaterialKind::Ebony, AppLanguage::Vietnamese) => "Gỗ mun",
                (MaterialKind::Ebony, AppLanguage::English) => "Ebony",
                (MaterialKind::AnimalBone, AppLanguage::Vietnamese) => "Xương",
                (MaterialKind::AnimalBone, AppLanguage::English) => "Bone",
            };
            if tier_mult > 1 {
                Some(format!(
                    "{} {} (={})",
                    format_num(total_qty),
                    label,
                    format_num(total_qty * tier_mult)
                ))
            } else {
                Some(format!("{} {}", format_num(total_qty), label))
            }
        }
        ConvertedValue::AllianceChest => match lang {
            AppLanguage::Vietnamese => Some(format!("{} Rương LM", format_num(total_qty))),
            AppLanguage::English => Some(format!("{} Alliance Chest", format_num(total_qty))),
        },
        ConvertedValue::Other => None,
    }
}

pub fn get_item_converted_display(itype: u32, isub: u32, total_qty: i64) -> Option<String> {
    get_item_converted_display_for_lang(itype, isub, total_qty, AppLanguage::Vietnamese)
}

#[allow(dead_code)]
pub fn format_in_millions(val: i64, lang: AppLanguage) -> String {
    match lang {
        AppLanguage::English => {
            if val >= 1_000_000_000 {
                format!("{:.2}B", (val as f64) / 1_000_000_000.0)
            } else if val >= 1_000_000 {
                format!("{:.2}M", (val as f64) / 1_000_000.0)
            } else if val >= 1_000 {
                format!("{:.1}k", (val as f64) / 1_000.0)
            } else {
                val.to_string()
            }
        }
        AppLanguage::Vietnamese => format_in_millions_vietnamese(val),
    }
}

#[allow(dead_code)]
pub fn format_in_millions_vietnamese(val: i64) -> String {
    if val >= 1_000_000_000 {
        format!("{:.2} tỷ", (val as f64) / 1_000_000_000.0)
    } else if val >= 1_000_000 {
        format!("{:.2}M", (val as f64) / 1_000_000.0)
    } else if val >= 1_000 {
        format!("{:.1}k", (val as f64) / 1_000.0)
    } else {
        val.to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemStat {
    #[serde(rename = "type")]
    pub itype: u32,
    #[serde(rename = "subType")]
    pub sub_type: u32,
    pub name_vi: String,
    pub name_en: String,
    pub category: String,
    pub sprites: Vec<String>,
    pub pic: String,
    pub total_quantity: i64,
    pub battle_count: usize,
    pub max_in_battle: i64,
    pub min_in_battle: i64,
    pub avg_per_battle: f64,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub by_battle_type: HashMap<String, i64>,
}

impl ItemStat {
    pub fn display_name(&self, lang: AppLanguage) -> &str {
        match lang {
            AppLanguage::English => {
                let trimmed = self.name_en.trim();
                let effective = if !trimmed.is_empty() {
                    trimmed
                } else {
                    self.name_vi.trim()
                };
                match effective {
                    "Thực phẩm" => "Food",
                    "Gỗ" => "Wood",
                    "Đá" => "Stone",
                    "Vàng" => "Gold",
                    "Đá quý" => "Gems",
                    "Tài nguyên khác" => "Other Resources",
                    other => {
                        if other == self.name_vi.trim() && self.itype == 1 {
                            match self.sub_type {
                                1 => "Food",
                                2 => "Wood",
                                3 => "Stone",
                                4 => "Gold",
                                5 => "Gems",
                                9 => "Crystals",
                                _ => other,
                            }
                        } else {
                            other
                        }
                    }
                }
            }
            AppLanguage::Vietnamese => &self.name_vi,
        }
    }

    pub fn raw_converted_value(&self) -> i64 {
        match get_item_conversion(self.itype, self.sub_type) {
            ConvertedValue::Resource { kind, multiplier } => {
                if kind == ResourceKind::ChoicePack {
                    self.total_quantity
                } else {
                    self.total_quantity * multiplier
                }
            }
            ConvertedValue::Exp(m) => self.total_quantity * m,
            ConvertedValue::Speedup { minutes, .. } => self.total_quantity * minutes,
            ConvertedValue::Gem(m) => self.total_quantity * m,
            ConvertedValue::ApRecovery(p) => self.total_quantity * p,
            ConvertedValue::EquipmentMaterial { tier_mult, .. } => self.total_quantity * tier_mult,
            _ => self.total_quantity,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlunderTierStat {
    pub tier: i32,
    pub count: usize,
    pub min_dmg: i32,
    pub max_dmg: i32,
    pub avg_dmg: f64,
    pub avg_crystal: i64,
    pub avg_res_packs: i64,
    pub avg_tomes: i64,
    pub avg_heal_spd: i64,
    pub avg_univ_spd: i64,
    pub starlight: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Statistics {
    pub total_battles: usize,
    pub avg_damage_pct: f64,
    pub min_damage_pct: i32,
    pub max_damage_pct: i32,
    pub item_stats: HashMap<String, ItemStat>,
    pub plunder_breakdown: HashMap<i32, PlunderTierStat>,
}

impl Statistics {
    pub fn compute_resources(&self) -> ResourceTotals {
        let mut totals = ResourceTotals::default();
        for it in self.item_stats.values() {
            if let ConvertedValue::Resource { kind, multiplier } = get_item_conversion(it.itype, it.sub_type) {
                let val = it.total_quantity * multiplier;
                match kind {
                    ResourceKind::Food => {
                        totals.food_val += val;
                        totals.food_packs += it.total_quantity;
                    }
                    ResourceKind::Wood => {
                        totals.wood_val += val;
                        totals.wood_packs += it.total_quantity;
                    }
                    ResourceKind::Stone => {
                        totals.stone_val += val;
                        totals.stone_packs += it.total_quantity;
                    }
                    ResourceKind::Gold => {
                        totals.gold_val += val;
                        totals.gold_packs += it.total_quantity;
                    }
                    ResourceKind::ChoicePack => {
                        totals.choice_val += val;
                        totals.choice_packs += it.total_quantity;
                    }
                }
            }
        }
        totals
    }

    pub fn compute_total_exp(&self) -> i64 {
        let mut total = 0;
        for it in self.item_stats.values() {
            if let ConvertedValue::Exp(mult) = get_item_conversion(it.itype, it.sub_type) {
                total += it.total_quantity * mult;
            }
        }
        total
    }

    pub fn compute_speedups_by_category(&self) -> (i64, i64, i64) {
        let mut training = 0;
        let mut healing = 0;
        let mut universal = 0;
        for it in self.item_stats.values() {
            if let ConvertedValue::Speedup { category, minutes } = get_item_conversion(it.itype, it.sub_type) {
                let m = it.total_quantity * minutes;
                match category {
                    "Huấn Luyện" => training += m,
                    "Chữa Lành" => healing += m,
                    "Đa Năng" => universal += m,
                    _ => universal += m,
                }
            }
        }
        (training, healing, universal)
    }

    pub fn compute_crystals(&self) -> i64 {
        let mut total = 0;
        for it in self.item_stats.values() {
            if (it.itype == 1 && it.sub_type == 9) || it.name_vi.contains("Pha Lê") || it.name_en.contains("Crystal") {
                total += it.total_quantity;
            }
        }
        total
    }

    pub fn compute_gems(&self) -> i64 {
        let mut total = 0;
        for it in self.item_stats.values() {
            if let ConvertedValue::Gem(mult) = get_item_conversion(it.itype, it.sub_type) {
                total += it.total_quantity * mult;
            }
        }
        total
    }

    pub fn compute_arrows_of_resistance(&self) -> i64 {
        self.item_stats.get("2_145").map(|it| it.total_quantity).unwrap_or(0)
    }

    pub fn compute_books_of_covenant(&self) -> i64 {
        self.item_stats.get("2_109").map(|it| it.total_quantity).unwrap_or(0)
    }

    pub fn compute_materials(&self) -> MaterialTotals {
        let mut totals = MaterialTotals::default();
        for it in self.item_stats.values() {
            if it.itype == 2 {
                match it.sub_type {
                    412 => totals.leather_normal += it.total_quantity,
                    419 => totals.leather_advanced += it.total_quantity,
                    413 => totals.iron_normal += it.total_quantity,
                    420 => totals.iron_advanced += it.total_quantity,
                    417 => totals.ebony_normal += it.total_quantity,
                    424 => totals.ebony_advanced += it.total_quantity,
                    414 => totals.bone_normal += it.total_quantity,
                    421 => totals.bone_advanced += it.total_quantity,
                    428 => totals.bone_elite += it.total_quantity,
                    435 => totals.bone_epic += it.total_quantity,
                    _ => {}
                }
            }
        }
        totals
    }

    pub fn compute_ap(&self) -> ApTotals {
        let mut totals = ApTotals::default();
        for it in self.item_stats.values() {
            if it.itype == 2 {
                match it.sub_type {
                    182 => totals.ap_50 += it.total_quantity,
                    124 => totals.ap_100 += it.total_quantity,
                    125 => totals.ap_500 += it.total_quantity,
                    126 => totals.ap_1000 += it.total_quantity,
                    _ => {}
                }
            }
        }
        totals
    }
}
