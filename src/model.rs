use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

pub fn format_num<T: std::fmt::Display>(n: T) -> String {
    let s = n.to_string();
    let is_neg = s.starts_with('-');
    let raw = if is_neg {
        s.strip_prefix('-').unwrap_or(&s)
    } else {
        &s
    };
    let parts: Vec<&str> = raw.split('.').collect();
    let int_part = parts[0];
    let mut res = String::new();
    let len = int_part.chars().count();
    for (i, c) in int_part.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            res.push(',');
        }
        res.push(c);
    }
    if parts.len() > 1 {
        res.push('.');
        res.push_str(parts[1]);
    }
    if is_neg {
        format!("-{}", res)
    } else {
        res
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterMode {
    #[serde(rename = "all-targets")]
    AllTargets,
    #[serde(rename = "motte")]
    Motte,
    #[serde(rename = "fort")]
    Fort,
    #[serde(rename = "barbarian")]
    Barbarian,
    #[serde(rename = "all-forts")]
    AllForts,
    #[serde(rename = "all-rewards")]
    AllRewards,
    #[serde(rename = "gathering")]
    Gathering,
    #[serde(rename = "pvp")]
    PvP,
}

impl FilterMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            FilterMode::AllTargets => "all-targets",
            FilterMode::Motte => "motte",
            FilterMode::Fort => "fort",
            FilterMode::Barbarian => "barbarian",
            FilterMode::AllForts => "all-forts",
            FilterMode::AllRewards => "all-rewards",
            FilterMode::Gathering => "gathering",
            FilterMode::PvP => "pvp",
        }
    }

    #[allow(dead_code)]
    pub fn display_label(&self) -> &'static str {
        match self {
            FilterMode::AllTargets => "Tất cả (Motte, Pháo Đài, Dã Man)",
            FilterMode::Motte => "Chỉ Motte (Motte Destroyed)",
            FilterMode::Fort => "Chỉ Pháo Đài (Barbarian Forts)",
            FilterMode::Barbarian => "Chỉ Dã Man (Normal Barbarians)",
            FilterMode::AllForts => "Cả Motte & Pháo Đài",
            FilterMode::AllRewards => "Tất cả thư có quà (All Loot)",
            FilterMode::Gathering => "Chỉ Thu Thập (Gathering)",
            FilterMode::PvP => "Chiến Đấu PvP (PvP Battles)",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "motte" => FilterMode::Motte,
            "fort" => FilterMode::Fort,
            "barbarian" => FilterMode::Barbarian,
            "all-forts" => FilterMode::AllForts,
            "all-rewards" => FilterMode::AllRewards,
            "gathering" | "gather" | "rss" => FilterMode::Gathering,
            "pvp" | "battle" | "combat" => FilterMode::PvP,
            _ => FilterMode::AllTargets,
        }
    }

    pub fn matches(&self, battle_type: &str) -> bool {
        match self {
            FilterMode::AllTargets => matches!(battle_type, "motte" | "fort" | "barbarian"),
            FilterMode::Motte => battle_type == "motte",
            FilterMode::Fort => battle_type == "fort",
            FilterMode::Barbarian => battle_type == "barbarian",
            FilterMode::AllForts => matches!(battle_type, "motte" | "fort"),
            FilterMode::AllRewards => battle_type != "pvp" && battle_type != "fort_combat",
            FilterMode::Gathering => battle_type == "gathering",
            FilterMode::PvP => battle_type == "pvp",
        }
    }
}

pub fn is_zero(v: &i64) -> bool {
    *v == 0
}

pub fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

pub fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

pub fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

pub fn is_false(v: &bool) -> bool {
    !*v
}

#[allow(dead_code)]
pub fn calculate_kill_points(t1: u64, t2: u64, t3: u64, t4: u64, t5: u64) -> f64 {
    (t1 as f64 * 0.2)
        + (t2 as f64 * 2.0)
        + (t3 as f64 * 4.0)
        + (t4 as f64 * 10.0)
        + (t5 as f64 * 20.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TroopUnitType {
    Infantry,
    Cavalry,
    Archer,
    Siege,
}

impl TroopUnitType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TroopUnitType::Infantry => "infantry",
            TroopUnitType::Cavalry => "cavalry",
            TroopUnitType::Archer => "archer",
            TroopUnitType::Siege => "siege",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TroopTier {
    T4,
    T5,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HospitalHealingCost {
    pub food: i64,
    pub wood: i64,
    pub stone: i64,
    pub gold: i64,
    pub base_healing_time_secs: f64,
    pub buffed_healing_time_secs: f64,
    pub final_healing_time_secs: f64,
}

/// Unit healing resource costs and base times per 1 unit according to docs/functions/hospital.md:
/// - T5: infantry: 320 foods, 320 woods, 160 golds; cavalry: 320 foods, 240 stones, 160 golds; archer: 320 woods, 240 stones, 160 golds; siege: 200 foods, 200 woods, 160 stones, 160 golds. Healing time: 4 secs/1 unit.
/// - T4: infantry: 120 foods, 120 woods, 8 golds; cavalry: 120 foods, 90 stones, 8 golds; archer: 120 woods, 90 stones, 8 golds; siege: 80 foods, 80 woods, 60 stones, 8 golds. Healing time: 3 secs/1 unit.
pub fn get_unit_healing_rss_base(tier: TroopTier, unit_type: TroopUnitType) -> (i64, i64, i64, i64, u32) {
    match tier {
        TroopTier::T5 => match unit_type {
            TroopUnitType::Infantry => (320, 320, 0, 160, 4),
            TroopUnitType::Cavalry => (320, 0, 240, 160, 4),
            TroopUnitType::Archer => (0, 320, 240, 160, 4),
            TroopUnitType::Siege => (200, 200, 160, 160, 4),
        },
        TroopTier::T4 => match unit_type {
            TroopUnitType::Infantry => (120, 120, 0, 8, 3),
            TroopUnitType::Cavalry => (120, 0, 90, 8, 3),
            TroopUnitType::Archer => (0, 120, 90, 8, 3),
            TroopUnitType::Siege => (80, 80, 60, 8, 3),
        },
    }
}

/// VIP Resource Cost Reductions from docs/functions/hospital.md:
/// - VIP 16: reduces Healing resources cost by 10%
/// - VIP 18: reduces Healing resources cost by 15%
pub fn get_vip_discount_multiplier(vip_level: u32) -> f64 {
    if vip_level >= 18 {
        0.85
    } else if vip_level >= 16 {
        0.90
    } else {
        1.00
    }
}

/// Alliance help application from docs/functions/hospital.md:
/// fn applyHelp(int helpCount, float healingTime) -> float {
///     return helpCount > 0 ? applyHelp(helpCount - 1, healingTime - (.01 * healingTime)) : healingTime;
/// }
pub fn apply_help(help_count: u32, healing_time: f64) -> f64 {
    let capped = help_count.min(30);
    if capped > 0 {
        apply_help(capped - 1, healing_time - (0.01 * healing_time))
    } else {
        healing_time
    }
}

/// Healing time calculation from docs/functions/hospital.md:
/// fn getTime(int woundedTroops, int healingTime, float healingSpeedBonus, int helpCount) -> float
pub fn get_time(wounded_troops: u64, healing_time_per_unit: u32, healing_speed_bonus: f64, help_count: u32) -> f64 {
    let mut final_healing_time = 0.0;
    if wounded_troops == 1 {
        final_healing_time = 3.0;
    } else if wounded_troops > 1 {
        final_healing_time = if healing_speed_bonus > 0.0 {
            (wounded_troops as f64 * healing_time_per_unit as f64) / (1.0 + healing_speed_bonus)
        } else {
            wounded_troops as f64 * healing_time_per_unit as f64
        };
    }

    let capped_helps = help_count.min(30);
    let calculated = if capped_helps > 0 {
        if 0.01 * final_healing_time < 180.0 {
            final_healing_time - (3.0 * capped_helps as f64 * 60.0)
        } else {
            apply_help(capped_helps, final_healing_time)
        }
    } else {
        final_healing_time
    };

    calculated.max(0.0)
}

/// Calculate healing cost and speedup times for a single troop batch.
pub fn calculate_hospital_cost(
    wounded: u64,
    tier: TroopTier,
    unit_type: TroopUnitType,
    healing_speed_bonus: f64,
    help_count: u32,
    vip_level: u32,
) -> HospitalHealingCost {
    if wounded == 0 {
        return HospitalHealingCost::default();
    }
    let (u_food, u_wood, u_stone, u_gold, time_per_unit) = get_unit_healing_rss_base(tier, unit_type);
    let discount = get_vip_discount_multiplier(vip_level);

    let raw_food = (wounded as f64 * u_food as f64 * discount).round() as i64;
    let raw_wood = (wounded as f64 * u_wood as f64 * discount).round() as i64;
    let raw_stone = (wounded as f64 * u_stone as f64 * discount).round() as i64;
    let raw_gold = (wounded as f64 * u_gold as f64 * discount).round() as i64;

    let base_time = if wounded == 1 { 3.0 } else { wounded as f64 * time_per_unit as f64 };
    let buffed_time = if wounded == 1 {
        3.0
    } else if healing_speed_bonus > 0.0 {
        base_time / (1.0 + healing_speed_bonus)
    } else {
        base_time
    };
    let final_time = get_time(wounded, time_per_unit, healing_speed_bonus, help_count);

    HospitalHealingCost {
        food: raw_food,
        wood: raw_wood,
        stone: raw_stone,
        gold: raw_gold,
        base_healing_time_secs: base_time,
        buffed_healing_time_secs: buffed_time,
        final_healing_time_secs: final_time,
    }
}

/// Deterministically resolve T4 and T5 split from severely wounded troops and lost power/KP.
/// Power per troop tier: T1 = 1, T2 = 2, T3 = 3, T4 = 4, T5 = 10 power.
/// KP per troop tier (PvP): T1 = 0.2, T2 = 2, T3 = 4, T4 = 10, T5 = 20 KP.
pub fn resolve_troop_tier_split(severely_wounded: u64, power_lost: u64, kp_lost: f64) -> (u64, u64) {
    if severely_wounded == 0 {
        return (0, 0);
    }
    // Power per unit: T4 = 4 power, T5 = 10 power (T1=1, T2=2, T3=3)
    if power_lost > 0 {
        let p = power_lost as f64;
        let w = severely_wounded as f64;
        // Solving: 4 * T4 + 10 * T5 = P and T4 + T5 = W
        // => 4 * (W - T5) + 10 * T5 = P => 6 * T5 = P - 4 * W => T5 = (P - 4 * W) / 6
        let t5 = ((p - 4.0 * w) / 6.0).round();
        if t5 >= 0.0 && t5 <= w {
            let t5_u = t5 as u64;
            let t4_u = severely_wounded.saturating_sub(t5_u);
            return (t4_u, t5_u);
        } else if p >= 7.0 * w {
            return (0, severely_wounded);
        } else {
            return (severely_wounded, 0);
        }
    }
    // Fallback: derive from kp_lost (T4 = 10 KP, T5 = 20 KP)
    if kp_lost > 0.0 {
        let w = severely_wounded as f64;
        let t5 = ((kp_lost - 10.0 * w) / 10.0).round();
        if t5 >= 0.0 && t5 <= w {
            let t5_u = t5 as u64;
            let t4_u = severely_wounded.saturating_sub(t5_u);
            return (t4_u, t5_u);
        } else if kp_lost >= 15.0 * w {
            return (0, severely_wounded);
        } else {
            return (severely_wounded, 0);
        }
    }
    // Default to T4 if no power or KP
    (severely_wounded, 0)
}

fn parse_commanders_yaml(
    yaml_text: &str,
) -> (
    std::collections::HashMap<u32, String>,
    std::collections::HashMap<u32, TroopUnitType>,
) {
    let mut name_map = std::collections::HashMap::new();
    let mut type_map = std::collections::HashMap::new();
    let mut current_id: Option<u32> = None;
    let mut current_name: Option<String> = None;
    let mut current_prime: bool = false;
    let mut current_unit_type: Option<TroopUnitType> = None;

    for raw_line in yaml_text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("  ") {
            if !rest.starts_with(' ') {
                if let Some(id_str) = rest.strip_suffix(':') {
                    if let Ok(id) = id_str.trim().parse::<u32>() {
                        if let (Some(prev_id), Some(prev_name)) = (current_id, current_name.take()) {
                            let display = if current_prime || prev_id == 618 {
                                format!("{} (P)", prev_name)
                            } else {
                                prev_name
                            };
                            name_map.insert(prev_id, display);
                            if let Some(ut) = current_unit_type.take() {
                                type_map.insert(prev_id, ut);
                            }
                        }
                        current_id = Some(id);
                        current_name = None;
                        current_prime = false;
                        current_unit_type = None;
                        continue;
                    }
                }
            }
        }

        if let Some(rest) = line.strip_prefix("    name: ") {
            let trimmed = rest.trim().trim_matches('"');
            if !trimmed.is_empty() {
                current_name = Some(trimmed.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("    prime: ") {
            current_prime = rest.trim() == "true";
        } else if current_unit_type.is_none() {
            let trimmed = line.trim();
            if let Some(talent) = trimmed.strip_prefix("- ") {
                match talent.trim() {
                    "infantry" => current_unit_type = Some(TroopUnitType::Infantry),
                    "cavalry" => current_unit_type = Some(TroopUnitType::Cavalry),
                    "archer" => current_unit_type = Some(TroopUnitType::Archer),
                    "engineering" => current_unit_type = Some(TroopUnitType::Siege),
                    _ => {}
                }
            }
        }
    }

    if let (Some(prev_id), Some(prev_name)) = (current_id, current_name.take()) {
        let display = if current_prime || prev_id == 618 {
            format!("{} (P)", prev_name)
        } else {
            prev_name
        };
        name_map.insert(prev_id, display);
        if let Some(ut) = current_unit_type.take() {
            type_map.insert(prev_id, ut);
        }
    }

    (name_map, type_map)
}

pub fn get_commander_name(id: u32) -> String {
    if id == 0 {
        return String::new();
    }
    static COMMANDER_MAPS: std::sync::OnceLock<(
        std::collections::HashMap<u32, String>,
        std::collections::HashMap<u32, TroopUnitType>,
    )> = std::sync::OnceLock::new();
    let (name_map, _) = COMMANDER_MAPS.get_or_init(|| {
        parse_commanders_yaml(include_str!("../data/commanders.yaml"))
    });
    name_map
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("Cmdr #{}", id))
}

pub fn get_commander_troop_type(id: u32) -> Option<TroopUnitType> {
    if id == 0 {
        return None;
    }
    static COMMANDER_MAPS: std::sync::OnceLock<(
        std::collections::HashMap<u32, String>,
        std::collections::HashMap<u32, TroopUnitType>,
    )> = std::sync::OnceLock::new();
    let (_, type_map) = COMMANDER_MAPS.get_or_init(|| {
        parse_commanders_yaml(include_str!("../data/commanders.yaml"))
    });
    type_map.get(&id).copied()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcEntry {
    pub name: String,
    pub sprite: String,
}

pub fn parse_npc_yaml(yaml_text: &str) -> std::collections::HashMap<u32, NpcEntry> {
    let mut map = std::collections::HashMap::new();
    let mut current_id: Option<u32> = None;
    let mut current_name: Option<String> = None;
    let mut current_sprite: Option<String> = None;

    for raw_line in yaml_text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("  ") {
            if !rest.starts_with(' ') {
                let trimmed = rest.trim().trim_end_matches(':').trim_matches('\'').trim_matches('"');
                if let Ok(id) = trimmed.parse::<u32>() {
                    if let (Some(prev_id), Some(prev_name)) = (current_id, current_name.take()) {
                        map.insert(
                            prev_id,
                            NpcEntry {
                                name: prev_name,
                                sprite: current_sprite.take().unwrap_or_default(),
                            },
                        );
                    }
                    current_id = Some(id);
                    current_name = None;
                    current_sprite = None;
                    continue;
                }
            }
        }

        let trimmed_line = line.trim_start();
        if let Some(rest) = trimmed_line.strip_prefix("name:") {
            let val = rest.trim().trim_matches('\'').trim_matches('"');
            if !val.is_empty() {
                current_name = Some(val.to_string());
            }
        } else if let Some(rest) = trimmed_line.strip_prefix("sprite:") {
            let val = rest.trim().trim_matches('\'').trim_matches('"');
            if !val.is_empty() {
                current_sprite = Some(val.to_string());
            }
        }
    }

    if let (Some(prev_id), Some(prev_name)) = (current_id, current_name.take()) {
        map.insert(
            prev_id,
            NpcEntry {
                name: prev_name,
                sprite: current_sprite.take().unwrap_or_default(),
            },
        );
    }

    map
}

pub fn get_npc_entry(id: u32) -> Option<NpcEntry> {
    if id == 0 {
        return None;
    }
    static NPC_MAP: std::sync::OnceLock<std::collections::HashMap<u32, NpcEntry>> =
        std::sync::OnceLock::new();
    let map = NPC_MAP.get_or_init(|| {
        let content = std::fs::read_to_string("data/npc.yaml")
            .ok()
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("data").join("npc.yaml")))
                    .and_then(|p| std::fs::read_to_string(p).ok())
            })
            .unwrap_or_else(|| include_str!("../data/npc.yaml").to_string());
        parse_npc_yaml(&content)
    });
    map.get(&id).cloned()
}

pub fn get_npc_name(id: u32) -> Option<String> {
    get_npc_entry(id).map(|e| e.name)
}

pub fn get_npc_name_by_level(lvl: u32) -> Option<String> {
    if lvl == 0 {
        return None;
    }
    // KvK Season of Conquest: Level 41-55 are English Soldiers
    if (41..=55).contains(&lvl) {
        let id = 150009 + (lvl - 41);
        if let Some(name) = get_npc_name(id) {
            return Some(name);
        }
    }
    // Regular Barbarians Level 1-40
    if (1..=40).contains(&lvl) {
        let id = 640 + lvl;
        if let Some(name) = get_npc_name(id) {
            return Some(name);
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct TroopCombatStats {
    pub primary_commander_id: u32,
    pub primary_commander_name: String,
    pub secondary_commander_id: u32,
    pub secondary_commander_name: String,
    pub primary_is_expertised: bool,
    pub secondary_is_expertised: bool,
    #[serde(default = "default_combat_type")]
    pub combat_type: String,
    pub kp_gained: f64,
    pub kp_lost: f64,
    pub dead_dealt: u64,
    pub dead_taken: u64,
    pub severely_wounded_dealt: u64,
    pub severely_wounded_taken: u64,
    pub battle_count: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session_key: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_death: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub last_time_raw: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_time_vn: String,
}

fn default_combat_type() -> String {
    "open-field".to_string()
}

impl TroopCombatStats {
    pub fn kills_dealt(&self) -> u64 {
        self.dead_dealt + self.severely_wounded_dealt
    }

    pub fn kills_taken(&self) -> u64 {
        self.dead_taken + self.severely_wounded_taken
    }

    pub fn troop_key(&self) -> String {
        let type_suffix = if !self.combat_type.is_empty() {
            format!("_{}", self.combat_type)
        } else {
            String::new()
        };
        if self.primary_commander_id > 0 || self.secondary_commander_id > 0 {
            format!("cmdr_{}_{}{}", self.primary_commander_id, self.secondary_commander_id, type_suffix)
        } else {
            let p = self.primary_commander_name.trim().to_lowercase();
            let s = self.secondary_commander_name.trim().to_lowercase();
            format!("name_{}_{}{}", p, s, type_suffix)
        }
    }

    pub fn display_pair_name(&self) -> String {
        let p = if self.primary_commander_name.trim().is_empty() {
            if self.primary_commander_id > 0 {
                format!("Cmdr #{}", self.primary_commander_id)
            } else {
                "Unknown".to_string()
            }
        } else {
            self.primary_commander_name.trim().to_string()
        };

        let s = self.secondary_commander_name.trim();
        if !s.is_empty() {
            format!("{} / {}", p, s)
        } else if self.secondary_commander_id > 0 {
            format!("{} / Cmdr #{}", p, self.secondary_commander_id)
        } else {
            p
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DateFilterPreset {
    #[serde(alias = "All", alias = "all")]
    AllTime,
    #[default]
    Today,
    Yesterday,
    #[serde(alias = "Days3")]
    Last3Days,
    #[serde(alias = "Days7")]
    Last7Days,
    #[serde(alias = "Days14")]
    Last14Days,
    #[serde(alias = "Days15")]
    Last15Days,
    #[serde(alias = "Days30")]
    Last30Days,
    Custom,
}

impl DateFilterPreset {
    pub fn to_days(self) -> Option<u32> {
        match self {
            DateFilterPreset::Today => Some(1),
            DateFilterPreset::Last3Days => Some(3),
            DateFilterPreset::Last7Days => Some(7),
            DateFilterPreset::Last14Days => Some(14),
            DateFilterPreset::Last15Days => Some(15),
            DateFilterPreset::Last30Days => Some(30),
            DateFilterPreset::Yesterday | DateFilterPreset::AllTime | DateFilterPreset::Custom => None,
        }
    }

    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            DateFilterPreset::AllTime => "Từ trước đến nay",
            DateFilterPreset::Today => "Hôm nay",
            DateFilterPreset::Yesterday => "Hôm qua",
            DateFilterPreset::Last3Days => "3 ngày gần nhất",
            DateFilterPreset::Last7Days => "7 ngày qua",
            DateFilterPreset::Last14Days => "14 ngày qua",
            DateFilterPreset::Last15Days => "15 ngày qua",
            DateFilterPreset::Last30Days => "30 ngày qua",
            DateFilterPreset::Custom => "Tùy chọn ngày",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SpeedupUnit {
    #[default]
    #[serde(rename = "minutes", alias = "Minutes")]
    Minutes,
    #[serde(rename = "hours", alias = "Hours")]
    Hours,
    #[serde(rename = "days", alias = "Days")]
    Days,
    #[serde(rename = "dhm", alias = "Dhm", alias = "DHM")]
    Dhm,
}

pub fn format_speedup_dhm(minutes: i64) -> String {
    if minutes <= 0 {
        return "0 phút".to_string();
    }
    let days = minutes / 1440;
    let rem = minutes % 1440;
    let hours = rem / 60;
    let mins = rem % 60;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{} ngày", days));
    }
    if hours > 0 {
        parts.push(format!("{} giờ", hours));
    }
    if mins > 0 || parts.is_empty() {
        parts.push(format!("{} phút", mins));
    }
    parts.join(" ")
}

pub fn format_speedup_dhm_short(minutes: i64) -> String {
    if minutes <= 0 {
        return "0p".to_string();
    }
    let days = minutes / 1440;
    let rem = minutes % 1440;
    let hours = rem / 60;
    let mins = rem % 60;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 {
        parts.push(format!("{}h", hours));
    }
    if mins > 0 || parts.is_empty() {
        parts.push(format!("{}p", mins));
    }
    parts.join(" ")
}

pub fn format_speedup_compact(minutes: i64) -> String {
    if minutes <= 0 {
        return "0m".to_string();
    }
    let days = minutes / 1440;
    let rem = minutes % 1440;
    let hours = rem / 60;
    let mins = rem % 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 {
        parts.push(format!("{}h", hours));
    }
    if mins > 0 || parts.is_empty() {
        parts.push(format!("{}m", mins));
    }
    parts.join(" ")
}

fn format_speedup_dhm_english(minutes: i64, short: bool) -> String {
    if minutes <= 0 {
        return if short {
            "0m".to_string()
        } else {
            "0 minutes".to_string()
        };
    }

    let days = minutes / 1440;
    let rem = minutes % 1440;
    let hours = rem / 60;
    let mins = rem % 60;
    let mut parts = Vec::new();

    if days > 0 {
        parts.push(if short {
            format!("{}d", days)
        } else if days == 1 {
            "1 day".to_string()
        } else {
            format!("{} days", days)
        });
    }
    if hours > 0 {
        parts.push(if short {
            format!("{}h", hours)
        } else if hours == 1 {
            "1 hour".to_string()
        } else {
            format!("{} hours", hours)
        });
    }
    if mins > 0 || parts.is_empty() {
        parts.push(if short {
            format!("{}m", mins)
        } else if mins == 1 {
            "1 minute".to_string()
        } else {
            format!("{} minutes", mins)
        });
    }

    parts.join(" ")
}

#[allow(dead_code)]
impl SpeedupUnit {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "h" | "hour" | "hours" | "gio" | "giờ" => SpeedupUnit::Hours,
            "d" | "day" | "days" | "ngay" | "ngày" => SpeedupUnit::Days,
            "dhm" | "ngaygio" | "ngày giờ" | "ngày giờ phút" => SpeedupUnit::Dhm,
            _ => SpeedupUnit::Minutes,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SpeedupUnit::Minutes => "Phút (Minutes)",
            SpeedupUnit::Hours => "Giờ (Hours)",
            SpeedupUnit::Days => "Ngày (Days)",
            SpeedupUnit::Dhm => "Ngày / Giờ / Phút (DHM)",
        }
    }

    pub fn short_suffix(&self) -> &'static str {
        match self {
            SpeedupUnit::Minutes => "p",
            SpeedupUnit::Hours => "h",
            SpeedupUnit::Days => "d",
            SpeedupUnit::Dhm => "",
        }
    }

    pub fn unit_name(&self) -> &'static str {
        match self {
            SpeedupUnit::Minutes => "phút",
            SpeedupUnit::Hours => "giờ",
            SpeedupUnit::Days => "ngày",
            SpeedupUnit::Dhm => "",
        }
    }

    pub fn format_duration(&self, minutes: f64) -> String {
        match self {
            SpeedupUnit::Minutes => {
                format!("{}{}", format_num(minutes.round() as i64), self.short_suffix())
            }
            SpeedupUnit::Hours => {
                let hours = minutes / 60.0;
                if (hours - hours.round()).abs() < 0.05 {
                    format!("{:.0}{}", hours, self.short_suffix())
                } else {
                    format!("{:.1}{}", hours, self.short_suffix())
                }
            }
            SpeedupUnit::Days => {
                let days = minutes / 1440.0;
                if (days - days.round()).abs() < 0.01 {
                    format!("{:.1}{}", days, self.short_suffix())
                } else {
                    format!("{:.2}{}", days, self.short_suffix())
                }
            }
            SpeedupUnit::Dhm => {
                format_speedup_dhm_short(minutes.round() as i64)
            }
        }
    }

    pub fn format_duration_for_language(
        &self,
        minutes: f64,
        language: AppLanguage,
    ) -> String {
        match self {
            SpeedupUnit::Minutes => format!(
                "{}{}",
                format_num(minutes.round() as i64),
                if language == AppLanguage::English {
                    "m"
                } else {
                    "p"
                }
            ),
            SpeedupUnit::Hours | SpeedupUnit::Days => self.format_duration(minutes),
            SpeedupUnit::Dhm => match language {
                AppLanguage::English => {
                    format_speedup_dhm_english(minutes.round() as i64, true)
                }
                AppLanguage::Vietnamese => format_speedup_dhm_short(minutes.round() as i64),
            },
        }
    }

    pub fn format_kpi(&self, minutes: i64, language: AppLanguage) -> (String, String) {
        match self {
            SpeedupUnit::Minutes => {
                let unit = match language {
                    AppLanguage::English => "minutes",
                    AppLanguage::Vietnamese => "phút",
                };
                (format_num(minutes), unit.to_string())
            }
            SpeedupUnit::Hours => {
                let hours = minutes as f64 / 60.0;
                let val_str = if (hours - hours.round()).abs() < 0.05 {
                    format!("{:.0}", hours)
                } else {
                    format!("{:.1}", hours)
                };
                let unit = match language {
                    AppLanguage::English => "hours",
                    AppLanguage::Vietnamese => "giờ",
                };
                (val_str, unit.to_string())
            }
            SpeedupUnit::Days => {
                let days = minutes as f64 / 1440.0;
                let val_str = if (days - days.round()).abs() < 0.01 {
                    format!("{:.1}", days)
                } else {
                    format!("{:.2}", days)
                };
                let unit = match language {
                    AppLanguage::English => "days",
                    AppLanguage::Vietnamese => "ngày",
                };
                (val_str, unit.to_string())
            }
            SpeedupUnit::Dhm => {
                let value = match language {
                    AppLanguage::English => format_speedup_dhm_english(minutes, false),
                    AppLanguage::Vietnamese => format_speedup_dhm(minutes),
                };
                (value, "".to_string())
            }
        }
    }
}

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

    #[allow(dead_code)]
    pub fn format_total_speedup_dhm(&self) -> String {
        format_speedup_dhm(self.total_speedup_minutes())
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

    #[allow(dead_code)]
    pub fn total_base_rss_val(&self) -> i64 {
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

    #[allow(dead_code)]
    pub fn compute_speedup_total_minutes(&self) -> i64 {
        let (train, heal, univ) = self.compute_speedups_by_category();
        train + heal + univ
    }

    #[allow(dead_code)]
    pub fn format_total_speedup_dhm(&self) -> String {
        format_speedup_dhm(self.compute_speedup_total_minutes())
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

    #[allow(dead_code)]
    pub fn compute_starlight_sculptures(&self) -> i64 {
        let mut total = 0;
        for it in self.item_stats.values() {
            if let ConvertedValue::Starlight = get_item_conversion(it.itype, it.sub_type) {
                total += it.total_quantity;
            }
        }
        total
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

    #[allow(dead_code)]
    pub fn compute_equipment_materials(&self) -> i64 {
        self.compute_materials().total_pieces()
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

    #[allow(dead_code)]
    pub fn compute_ap_points(&self) -> i64 {
        self.compute_ap().total_ap_points()
    }

    #[allow(dead_code)]
    pub fn compute_alliance_chests(&self) -> i64 {
        let mut total = 0;
        for it in self.item_stats.values() {
            if it.itype == 4 {
                total += it.total_quantity;
            }
        }
        total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppTheme {
    #[default]
    #[serde(rename = "dark", alias = "Dark")]
    Dark,
    #[serde(rename = "light", alias = "Light")]
    Light,
}

impl AppTheme {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            AppTheme::Dark => "Giao diện: Tối",
            AppTheme::Light => "Giao diện: Sáng",
        }
    }

    pub fn toggle(&self) -> Self {
        match self {
            AppTheme::Dark => AppTheme::Light,
            AppTheme::Light => AppTheme::Dark,
        }
    }

    #[allow(dead_code)]
    pub fn is_dark(&self) -> bool {
        matches!(self, AppTheme::Dark)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CloseBehavior {
    #[serde(rename = "tray", alias = "Tray", alias = "MinimizeToTray")]
    #[default]
    Tray,
    #[serde(rename = "close", alias = "Close", alias = "Quit")]
    Close,
}

#[allow(dead_code)]
impl CloseBehavior {
    pub fn label(&self) -> &'static str {
        match self {
            CloseBehavior::Tray => "Thu nhỏ vào Khay (Tray icon)",
            CloseBehavior::Close => "Thoát ứng dụng (Close)",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            CloseBehavior::Tray => "Bấm X sẽ ẩn vào khay hệ thống, ứng dụng vẫn tiếp tục theo dõi thư",
            CloseBehavior::Close => "Bấm X sẽ dừng theo dõi và tắt ứng dụng hoàn toàn",
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppLanguage {
    #[default]
    #[serde(rename = "vi")]
    Vietnamese,
    #[serde(rename = "en")]
    English,
}

impl std::fmt::Display for AppLanguage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppLanguage::Vietnamese => write!(f, "Tiếng Việt"),
            AppLanguage::English => write!(f, "English"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OverlayDisplayMode {
    #[default]
    #[serde(alias = "Full", alias = "cards")]
    Cards,
    #[serde(alias = "Mini", alias = "mini", alias = "minihud")]
    MiniHud,
    #[serde(alias = "combined")]
    Combined,
    #[serde(alias = "hidden")]
    Hidden,
}

impl OverlayDisplayMode {
    pub fn next(&self) -> Self {
        match self {
            Self::Cards => Self::MiniHud,
            Self::MiniHud => Self::Combined,
            Self::Combined => Self::Hidden,
            Self::Hidden => Self::Cards,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinnedItemKey {
    CatalogItem {
        itype: u32,
        #[serde(alias = "sub_type")]
        isub: u32,
        canonical_name: String,
    },
    SpeedupUniversal,
    SpeedupTraining,
    SpeedupHealing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OverlayFadeStyle {
    #[default]
    Dim,
    Hide,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OverlayConfig {
    #[serde(default = "default_overlay_enabled")]
    pub enabled: bool,
    #[serde(default = "default_overlay_filter")]
    pub filter: FilterMode,
    #[serde(default = "default_overlay_opacity")]
    pub opacity: f32,
    #[serde(default = "default_overlay_text_color")]
    pub text_color_hex: String,
    #[serde(default = "default_overlay_accent_hex")]
    pub accent_color_hex: String,
    #[serde(default = "default_overlay_offset_x")]
    pub offset_x: f32,
    #[serde(default = "default_overlay_offset_y")]
    pub offset_y: f32,
    #[serde(default = "default_overlay_width")]
    pub width: f32,
    #[serde(default = "default_overlay_font_size")]
    pub font_size: f32,
    #[serde(default = "default_overlay_mode")]
    pub mode: OverlayDisplayMode,
    #[serde(default = "default_overlay_pinned_items")]
    pub pinned_items: Vec<PinnedItemKey>,
    #[serde(default = "default_overlay_hotkey_enabled")]
    pub hotkey_enabled: bool,
    #[serde(default = "default_overlay_transparent_bg")]
    pub transparent_bg: bool,
    #[serde(default = "default_overlay_fade_timeout_secs")]
    pub fade_timeout_secs: u32,
    #[serde(default)]
    pub fade_style: OverlayFadeStyle,
    #[serde(default = "default_overlay_fade_dim_opacity")]
    pub fade_dim_opacity: f32,
    #[serde(default = "default_overlay_card_count")]
    pub card_count: u32,
}

fn default_overlay_enabled() -> bool {
    false
}

fn default_overlay_filter() -> FilterMode {
    FilterMode::AllRewards
}

fn default_overlay_opacity() -> f32 {
    0.85
}

fn default_overlay_text_color() -> String {
    "#F8FAFC".to_string()
}

fn default_overlay_accent_hex() -> String {
    "#38BDF8".to_string()
}

fn default_overlay_offset_x() -> f32 {
    16.0
}

fn default_overlay_offset_y() -> f32 {
    60.0
}

fn default_overlay_width() -> f32 {
    240.0
}

fn default_overlay_font_size() -> f32 {
    10.5
}

pub fn default_overlay_mode() -> OverlayDisplayMode {
    OverlayDisplayMode::Cards
}

pub fn default_overlay_pinned_items() -> Vec<PinnedItemKey> {
    vec![
        PinnedItemKey::CatalogItem {
            itype: 1,
            isub: 2,
            canonical_name: "Gems".to_string(),
        },
        PinnedItemKey::CatalogItem {
            itype: 2,
            isub: 3,
            canonical_name: "Book of Covenant".to_string(),
        },
        PinnedItemKey::CatalogItem {
            itype: 2,
            isub: 4,
            canonical_name: "Arrow of Resistance".to_string(),
        },
        PinnedItemKey::SpeedupUniversal,
    ]
}

pub fn default_overlay_hotkey_enabled() -> bool {
    true
}

pub fn default_overlay_transparent_bg() -> bool {
    false
}

pub fn default_overlay_fade_timeout_secs() -> u32 {
    0
}

pub fn default_overlay_fade_dim_opacity() -> f32 {
    0.25
}

pub fn default_overlay_card_count() -> u32 {
    3
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            enabled: default_overlay_enabled(),
            filter: default_overlay_filter(),
            opacity: default_overlay_opacity(),
            text_color_hex: default_overlay_text_color(),
            accent_color_hex: default_overlay_accent_hex(),
            offset_x: default_overlay_offset_x(),
            offset_y: default_overlay_offset_y(),
            width: default_overlay_width(),
            font_size: default_overlay_font_size(),
            mode: default_overlay_mode(),
            pinned_items: default_overlay_pinned_items(),
            hotkey_enabled: default_overlay_hotkey_enabled(),
            transparent_bg: default_overlay_transparent_bg(),
            fade_timeout_secs: default_overlay_fade_timeout_secs(),
            fade_style: OverlayFadeStyle::default(),
            fade_dim_opacity: default_overlay_fade_dim_opacity(),
            card_count: default_overlay_card_count(),
        }
    }
}

#[allow(dead_code)]
pub fn parse_hex_color(hex: &str) -> Option<[u8; 4]> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some([r, g, b, 255])
    } else if s.len() == 8 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        let a = u8::from_str_radix(&s[6..8], 16).ok()?;
        Some([r, g, b, a])
    } else {
        None
    }
}

fn default_true() -> bool {
    true
}

fn default_backup_interval_minutes() -> u32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloudAuthConfig {
    #[serde(default)]
    pub supabase_url: Option<String>,
    #[serde(default)]
    pub anon_key: Option<String>,
    #[serde(skip)]
    pub access_token: Option<String>,
    #[serde(skip)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub user_email: Option<String>,
    #[serde(default)]
    pub last_synced: Option<String>,
    #[serde(default)]
    pub auto_backup: bool,
    #[serde(default = "default_backup_interval_minutes")]
    pub backup_interval_minutes: u32,
    #[serde(default = "default_true")]
    pub backup_on_exit: bool,
    #[serde(default = "default_true")]
    pub stay_login: bool,
}

impl CloudAuthConfig {
    pub fn is_logged_in(&self) -> bool {
        self.access_token.is_some() || self.refresh_token.is_some() || self.user_id.is_some()
    }

    pub fn logout(&mut self) {
        self.access_token = None;
        self.refresh_token = None;
        self.user_id = None;
        self.user_email = None;
        self.last_synced = None;
    }

    pub fn clamped_interval_minutes(&self) -> u32 {
        self.backup_interval_minutes.clamp(5, 1440)
    }

    pub fn get_credentials(&self) -> (String, String) {
        let url = self
            .supabase_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(crate::cloud_sync::DEFAULT_SUPABASE_URL)
            .trim()
            .to_string();
        let key = self
            .anon_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(crate::cloud_sync::DEFAULT_SUPABASE_ANON_KEY)
            .trim()
            .to_string();
        (url, key)
    }
}

impl Default for CloudAuthConfig {
    fn default() -> Self {
        Self {
            supabase_url: None,
            anon_key: None,
            access_token: None,
            refresh_token: None,
            user_id: None,
            user_email: None,
            last_synced: None,
            auto_backup: false,
            backup_interval_minutes: 30,
            backup_on_exit: true,
            stay_login: true,
        }
    }
}

#[cfg(windows)]
mod secret_store {
    use std::fs;
    use std::path::{Path, PathBuf};

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            pDataIn: *const DataBlob,
            szDataDescr: *const u16,
            pOptionalEntropy: *const DataBlob,
            pvReserved: *mut std::ffi::c_void,
            pPromptStruct: *mut std::ffi::c_void,
            dwFlags: u32,
            pDataOut: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            pDataIn: *const DataBlob,
            ppszDataDescr: *mut *mut u16,
            pOptionalEntropy: *const DataBlob,
            pvReserved: *mut std::ffi::c_void,
            pPromptStruct: *mut std::ffi::c_void,
            dwFlags: u32,
            pDataOut: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hMem: isize) -> isize;
    }

    fn auth_token_path(config_path: &Path) -> PathBuf {
        config_path.with_file_name("rok_auth.dat")
    }

    pub fn save_secure_tokens(config_path: &Path, access: Option<&str>, refresh: Option<&str>) {
        let auth_path = auth_token_path(config_path);
        let a = access.unwrap_or("").trim();
        let r = refresh.unwrap_or("").trim();
        if a.is_empty() && r.is_empty() {
            let _ = fs::remove_file(&auth_path);
            return;
        }

        let raw = format!("{}\n{}", a, r);
        let in_blob = DataBlob {
            cb_data: raw.len() as u32,
            pb_data: raw.as_ptr() as *mut u8,
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };

        unsafe {
            if CryptProtectData(
                &in_blob,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                1,
                &mut out_blob,
            ) != 0 {
                let bytes = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
                let _ = fs::write(&auth_path, bytes);
                LocalFree(out_blob.pb_data as isize);
            }
        }
    }

    pub fn load_secure_tokens(config_path: &Path) -> (Option<String>, Option<String>) {
        let auth_path = auth_token_path(config_path);
        let bytes = match fs::read(&auth_path) {
            Ok(b) if !b.is_empty() => b,
            _ => return (None, None),
        };

        let in_blob = DataBlob {
            cb_data: bytes.len() as u32,
            pb_data: bytes.as_ptr() as *mut u8,
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };

        unsafe {
            if CryptUnprotectData(
                &in_blob,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                1,
                &mut out_blob,
            ) != 0 {
                let decrypted = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
                let text = String::from_utf8_lossy(decrypted).to_string();
                LocalFree(out_blob.pb_data as isize);
                if let Some((acc, ref_)) = text.split_once('\n') {
                    let a = if acc.trim().is_empty() { None } else { Some(acc.trim().to_string()) };
                    let r = if ref_.trim().is_empty() { None } else { Some(ref_.trim().to_string()) };
                    return (a, r);
                }
            }
        }
        (None, None)
    }
}

#[cfg(not(windows))]
mod secret_store {
    use std::path::Path;
    pub fn save_secure_tokens(_config_path: &Path, _access: Option<&str>, _refresh: Option<&str>) {}
    pub fn load_secure_tokens(_config_path: &Path) -> (Option<String>, Option<String>) {
        (None, None)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct UserCloudSettings {
    #[serde(default)]
    pub main_account_uids: Vec<String>,
    #[serde(default)]
    pub ignore_non_main_reports: Option<bool>,
    #[serde(default)]
    pub speedup_unit: Option<SpeedupUnit>,
    #[serde(default)]
    pub theme: Option<AppTheme>,
    #[serde(default)]
    pub language: Option<AppLanguage>,
    #[serde(default)]
    pub overlay: Option<OverlayConfig>,
    #[serde(default)]
    pub healing_speed_bonus: Option<f64>,
    #[serde(default)]
    pub alliance_helps_count: Option<u32>,
    #[serde(default)]
    pub vip_level: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub close_behavior: CloseBehavior,
    #[serde(default)]
    pub speedup_unit: SpeedupUnit,
    #[serde(default)]
    pub theme: AppTheme,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub mail_dir: Option<PathBuf>,
    #[serde(default)]
    pub mode: Option<FilterMode>,
    #[serde(default = "default_true")]
    pub auto_scan: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_autostart_minimized")]
    pub autostart_minimized: bool,
    #[serde(default)]
    pub overlay: OverlayConfig,
    #[serde(default)]
    pub cloud_auth: CloudAuthConfig,
    #[serde(default)]
    pub main_account_uids: Vec<String>,
    #[serde(default = "default_true")]
    pub ignore_non_main_reports: bool,
    #[serde(default = "default_healing_speed_bonus")]
    pub healing_speed_bonus: f64,
    #[serde(default = "default_alliance_helps_count")]
    pub alliance_helps_count: u32,
    #[serde(default)]
    pub vip_level: u32,
}

fn default_healing_speed_bonus() -> f64 {
    0.85
}

fn default_alliance_helps_count() -> u32 {
    30
}

fn default_autostart_minimized() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            close_behavior: CloseBehavior::Tray,
            speedup_unit: SpeedupUnit::Minutes,
            theme: AppTheme::Dark,
            language: AppLanguage::default(),
            mail_dir: None,
            mode: None,
            auto_scan: true,
            autostart: false,
            autostart_minimized: true,
            overlay: OverlayConfig::default(),
            cloud_auth: CloudAuthConfig::default(),
            main_account_uids: Vec::new(),
            ignore_non_main_reports: true,
            healing_speed_bonus: default_healing_speed_bonus(),
            alliance_helps_count: default_alliance_helps_count(),
            vip_level: 0,
        }
    }
}

impl AppConfig {
    pub fn extract_cloud_settings(&self) -> UserCloudSettings {
        UserCloudSettings {
            main_account_uids: self.main_account_uids.clone(),
            ignore_non_main_reports: Some(self.ignore_non_main_reports),
            speedup_unit: Some(self.speedup_unit),
            theme: Some(self.theme),
            language: Some(self.language),
            overlay: Some(self.overlay.clone()),
            healing_speed_bonus: Some(self.healing_speed_bonus),
            alliance_helps_count: Some(self.alliance_helps_count),
            vip_level: Some(self.vip_level),
        }
    }

    pub fn apply_cloud_settings(&mut self, s: &UserCloudSettings) -> bool {
        let mut changed = false;
        if !s.main_account_uids.is_empty() && self.main_account_uids != s.main_account_uids {
            self.main_account_uids = s.main_account_uids.clone();
            changed = true;
        }
        if let Some(ign) = s.ignore_non_main_reports {
            if self.ignore_non_main_reports != ign {
                self.ignore_non_main_reports = ign;
                changed = true;
            }
        }
        if let Some(unit) = s.speedup_unit {
            if self.speedup_unit != unit {
                self.speedup_unit = unit;
                changed = true;
            }
        }
        if let Some(theme) = s.theme {
            if self.theme != theme {
                self.theme = theme;
                changed = true;
            }
        }
        if let Some(lang) = s.language {
            if self.language != lang {
                self.language = lang;
                changed = true;
            }
        }
        if let Some(ref ov) = s.overlay {
            if &self.overlay != ov {
                self.overlay = ov.clone();
                changed = true;
            }
        }
        if let Some(bonus) = s.healing_speed_bonus {
            if (self.healing_speed_bonus - bonus).abs() > f64::EPSILON {
                self.healing_speed_bonus = bonus;
                changed = true;
            }
        }
        if let Some(helps) = s.alliance_helps_count {
            let capped = helps.min(30);
            if self.alliance_helps_count != capped {
                self.alliance_helps_count = capped;
                changed = true;
            }
        }
        if let Some(vip) = s.vip_level {
            if self.vip_level != vip {
                self.vip_level = vip;
                changed = true;
            }
        }
        changed
    }

    pub fn config_path() -> PathBuf {
        let cur = PathBuf::from("rok_config.json");
        if cur.exists() || cur.with_extension("tmp").exists() {
            return cur;
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                let candidate = parent.join("rok_config.json");
                if candidate.exists() || candidate.with_extension("tmp").exists() {
                    return candidate;
                }
                if let Ok(m) = std::fs::metadata(parent) {
                    if !m.permissions().readonly() {
                        return candidate;
                    }
                }
            }
        }
        cur
    }

    pub fn load() -> Self {
        let p = Self::config_path();
        let mut cfg = if let Ok(data) = std::fs::read_to_string(&p) {
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            let tmp = p.with_extension("tmp");
            if let Ok(data) = std::fs::read_to_string(&tmp) {
                serde_json::from_str(&data).unwrap_or_default()
            } else {
                Self::default()
            }
        };

        let (acc, ref_) = secret_store::load_secure_tokens(&p);
        if cfg.cloud_auth.stay_login && (acc.is_some() || ref_.is_some()) {
            cfg.cloud_auth.access_token = acc;
            cfg.cloud_auth.refresh_token = ref_;
        } else {
            cfg.cloud_auth.access_token = None;
            cfg.cloud_auth.refresh_token = None;
            cfg.cloud_auth.user_id = None;
            cfg.cloud_auth.user_email = None;
        }
        cfg
    }

    pub fn prepare_for_disk(&self) -> Self {
        let mut cfg = self.clone();
        if !cfg.cloud_auth.stay_login {
            cfg.cloud_auth.user_id = None;
            cfg.cloud_auth.user_email = None;
        }
        cfg
    }

    pub fn save(&self) {
        let p = Self::config_path();
        let tmp = p.with_extension("tmp");
        let cfg_to_write = self.prepare_for_disk();

        if let Ok(data) = serde_json::to_string_pretty(&cfg_to_write) {
            let write_ok = (|| -> std::io::Result<()> {
                use std::io::Write;
                let mut file = std::fs::File::create(&tmp)?;
                file.write_all(data.as_bytes())?;
                file.sync_all()?;
                Ok(())
            })()
            .is_ok();

            if write_ok {
                if std::fs::rename(&tmp, &p).is_err() {
                    let _ = std::fs::remove_file(&p);
                    let _ = std::fs::rename(&tmp, &p);
                }
                let (acc_to_save, ref_to_save) = if self.cloud_auth.stay_login {
                    (
                        self.cloud_auth.access_token.as_deref(),
                        self.cloud_auth.refresh_token.as_deref(),
                    )
                } else {
                    (None, None)
                };
                secret_store::save_secure_tokens(&p, acc_to_save, ref_to_save);
            } else {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
}

#[allow(dead_code)]
pub fn format_barbarian_target(levels: &[u32]) -> (String, String) {
    format_barbarian_target_with_npc(levels, &[])
}

pub fn format_barbarian_target_with_npc(levels: &[u32], npc_types: &[u32]) -> (String, String) {
    if levels.is_empty() {
        if let Some(nt) = npc_types.first() {
            if let Some(name) = get_npc_name(*nt) {
                return ("".to_string(), name);
            }
        }
        return ("".to_string(), "Barbarians".to_string());
    }
    let min_lvl = *levels.iter().min().unwrap_or(&0);
    let max_lvl = *levels.iter().max().unwrap_or(&0);
    let count = levels.len();

    if count == 1 {
        let lvl = min_lvl;
        if let Some(nt) = npc_types.first() {
            if *nt > 0 {
                if let Some(name) = get_npc_name(*nt) {
                    return (lvl.to_string(), name);
                }
            }
        }
        if let Some(name) = get_npc_name_by_level(lvl) {
            return (lvl.to_string(), name);
        }
        return (lvl.to_string(), format!("Lvl {} Barbarians", lvl));
    }

    let base_name = if let Some(first_nt) = npc_types.iter().find(|&&nt| nt > 0) {
        if let Some(name) = get_npc_name(*first_nt) {
            if name.ends_with("English Soldiers") {
                "English Soldiers"
            } else if name.ends_with("Barbarian Heavy Achers") {
                "Barbarian Heavy Achers"
            } else if name.ends_with("Barbarian Blitz Hunters") {
                "Barbarian Blitz Hunters"
            } else {
                "Barbarians"
            }
        } else if min_lvl >= 41 {
            "English Soldiers"
        } else {
            "Barbarians"
        }
    } else if min_lvl >= 41 {
        "English Soldiers"
    } else {
        "Barbarians"
    };

    if min_lvl == max_lvl {
        (
            min_lvl.to_string(),
            format!("Lvl {} {} (x{})", min_lvl, base_name, count),
        )
    } else {
        (
            format!("{}-{}", min_lvl, max_lvl),
            format!("Lvl {}-{} {} (x{})", min_lvl, max_lvl, base_name, count),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_npc_yaml_lookup() {
        assert_eq!(get_npc_name(641), Some("Lvl 1 Barbarians".to_string()));
        assert_eq!(get_npc_name(665), Some("Lvl 25 Barbarians".to_string()));
        assert_eq!(get_npc_name(807), Some("Lvl 1 Barbarian Heavy Achers".to_string()));
        assert_eq!(get_npc_name(901), Some("Lvl 1 Barbarian Blitz Hunters".to_string()));
        assert_eq!(get_npc_name(150009), Some("Lvl 41 English Soldiers".to_string()));
        assert_eq!(get_npc_name(150020), Some("Lvl 52 English Soldiers".to_string()));

        assert_eq!(get_npc_name_by_level(25), Some("Lvl 25 Barbarians".to_string()));
        assert_eq!(get_npc_name_by_level(52), Some("Lvl 52 English Soldiers".to_string()));

        let (lvl, tgt) = format_barbarian_target_with_npc(&[52], &[150020]);
        assert_eq!(lvl, "52");
        assert_eq!(tgt, "Lvl 52 English Soldiers");

        let (lvl, tgt) = format_barbarian_target_with_npc(&[47, 50, 52], &[150020]);
        assert_eq!(lvl, "47-52");
        assert_eq!(tgt, "Lvl 47-52 English Soldiers (x3)");
    }

    #[test]
    fn test_format_num() {
        assert_eq!(format_num(0), "0");
        assert_eq!(format_num(100), "100");
        assert_eq!(format_num(1000), "1,000");
        assert_eq!(format_num(1234567), "1,234,567");
        assert_eq!(format_num(-1234567), "-1,234,567");
        assert_eq!(format_num(-50), "-50");
        assert_eq!(format_num(1234.56), "1,234.56");
    }

    #[test]
    fn test_battle_record_item_quantity() {
        let rec = BattleRecord {
            filename: "test.mail".into(),
            mail_id: "123".into(),
            battle_type: "motte".into(),
            time_raw: 100,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Motte 12".into(),
            target_level: "12".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 50,
            plunder_tier: 6,
            items: vec![
                ItemDrop {
                    itype: 1,
                    sub_type: 9,
                    value: 500,
                    pic: "".into(),
                    name_vi: "Pha Lê".into(),
                    name_en: "Crystals".into(),
                    category: "".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 1,
                    sub_type: 9,
                    value: 250,
                    pic: "".into(),
                    name_vi: "Pha Lê".into(),
                    name_en: "Crystals".into(),
                    category: "".into(),
                    sprites: vec![],
                },
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        assert_eq!(rec.item_quantity(1, 9), 750);
        assert_eq!(rec.item_quantity(2, 7006), 0);
    }

    #[test]
    fn test_speedup_unit_formatting() {
        let mins = SpeedupUnit::Minutes;
        let hrs = SpeedupUnit::Hours;
        let days = SpeedupUnit::Days;

        assert_eq!(mins.format_duration(120.0), "120p");
        assert_eq!(hrs.format_duration(120.0), "2h");
        assert_eq!(hrs.format_duration(90.0), "1.5h");
        assert_eq!(days.format_duration(1440.0), "1.0d");
        assert_eq!(days.format_duration(2160.0), "1.50d");

        let (val_m, unit_m) = mins.format_kpi(720, AppLanguage::Vietnamese);
        assert_eq!(val_m, "720");
        assert_eq!(unit_m, "phút");

        let (val_h, unit_h) = hrs.format_kpi(720, AppLanguage::Vietnamese);
        assert_eq!(val_h, "12");
        assert_eq!(unit_h, "giờ");

        let (val_d, unit_d) = days.format_kpi(2880, AppLanguage::Vietnamese);
        assert_eq!(val_d, "2.0");
        assert_eq!(unit_d, "ngày");

        let dhm = SpeedupUnit::Dhm;
        assert_eq!(dhm.format_duration(120.0), "2h");
        assert_eq!(dhm.format_duration(150.0), "2h 30p");
        assert_eq!(dhm.format_duration(1440.0), "1d");
        assert_eq!(dhm.format_duration(1500.0), "1d 1h");
        assert_eq!(dhm.format_duration(2910.0), "2d 30p");

        let (val_dhm, unit_dhm) = dhm.format_kpi(1500, AppLanguage::Vietnamese);
        assert_eq!(val_dhm, "1 ngày 1 giờ");
        assert_eq!(unit_dhm, "");

        assert_eq!(format_speedup_dhm(0), "0 phút");
        assert_eq!(format_speedup_dhm(45), "45 phút");
        assert_eq!(format_speedup_dhm(125), "2 giờ 5 phút");
        assert_eq!(format_speedup_dhm(1500), "1 ngày 1 giờ");
        assert_eq!(format_speedup_dhm(2910), "2 ngày 30 phút");

        assert_eq!(SpeedupUnit::from_str_loose("hours"), SpeedupUnit::Hours);
        assert_eq!(SpeedupUnit::from_str_loose("d"), SpeedupUnit::Days);
        assert_eq!(SpeedupUnit::from_str_loose("minutes"), SpeedupUnit::Minutes);
        assert_eq!(SpeedupUnit::from_str_loose("dhm"), SpeedupUnit::Dhm);
        assert_eq!(SpeedupUnit::from_str_loose("ngày giờ"), SpeedupUnit::Dhm);
    }

    #[test]
    fn test_speedup_formatting_is_localized() {
        assert_eq!(
            SpeedupUnit::Minutes.format_kpi(125, AppLanguage::English),
            ("125".into(), "minutes".into())
        );
        assert_eq!(
            SpeedupUnit::Minutes.format_duration_for_language(125.0, AppLanguage::English),
            "125m"
        );
        assert_eq!(
            SpeedupUnit::Hours.format_kpi(90, AppLanguage::English),
            ("1.5".into(), "hours".into())
        );
        assert_eq!(
            SpeedupUnit::Hours.format_duration_for_language(90.0, AppLanguage::English),
            "1.5h"
        );
        assert_eq!(
            SpeedupUnit::Days.format_kpi(2160, AppLanguage::English),
            ("1.50".into(), "days".into())
        );
        assert_eq!(
            SpeedupUnit::Days.format_duration_for_language(2160.0, AppLanguage::English),
            "1.50d"
        );
        assert_eq!(
            SpeedupUnit::Dhm.format_kpi(1595, AppLanguage::English),
            ("1 day 2 hours 35 minutes".into(), "".into())
        );
        assert_eq!(
            SpeedupUnit::Dhm.format_duration_for_language(1595.0, AppLanguage::English),
            "1d 2h 35m"
        );

        assert_eq!(
            SpeedupUnit::Minutes.format_kpi(125, AppLanguage::Vietnamese),
            ("125".into(), "phút".into())
        );
        assert_eq!(
            SpeedupUnit::Minutes.format_duration_for_language(125.0, AppLanguage::Vietnamese),
            "125p"
        );
        assert_eq!(
            SpeedupUnit::Hours.format_kpi(90, AppLanguage::Vietnamese),
            ("1.5".into(), "giờ".into())
        );
        assert_eq!(
            SpeedupUnit::Hours.format_duration_for_language(90.0, AppLanguage::Vietnamese),
            "1.5h"
        );
        assert_eq!(
            SpeedupUnit::Days.format_kpi(2160, AppLanguage::Vietnamese),
            ("1.50".into(), "ngày".into())
        );
        assert_eq!(
            SpeedupUnit::Days.format_duration_for_language(2160.0, AppLanguage::Vietnamese),
            "1.50d"
        );
        assert_eq!(
            SpeedupUnit::Dhm.format_kpi(1595, AppLanguage::Vietnamese),
            ("1 ngày 2 giờ 35 phút".into(), "".into())
        );
        assert_eq!(
            SpeedupUnit::Dhm.format_duration_for_language(1595.0, AppLanguage::Vietnamese),
            "1d 2h 35p"
        );
    }

    #[test]
    fn test_close_behavior_and_config() {
        assert_eq!(CloseBehavior::default(), CloseBehavior::Tray);

        let cfg_json = r#"{"close_behavior":"close","speedup_unit":"hours","mail_dir":"C:\\test\\mail","mode":"all-targets","autostart":true,"autostart_minimized":true}"#;
        let cfg: AppConfig = serde_json::from_str(cfg_json).unwrap();
        assert_eq!(cfg.close_behavior, CloseBehavior::Close);
        assert_eq!(cfg.speedup_unit, SpeedupUnit::Hours);
        assert_eq!(cfg.mail_dir, Some(PathBuf::from(r"C:\test\mail")));
        assert_eq!(cfg.mode, Some(FilterMode::AllTargets));
        assert_eq!(cfg.theme, AppTheme::Dark);
        assert!(cfg.autostart);
        assert!(cfg.autostart_minimized);

        let serialized = serde_json::to_string(&cfg).unwrap();
        assert!(serialized.contains(r#""close_behavior":"close""#));
        assert!(serialized.contains(r#""speedup_unit":"hours""#));
        assert!(serialized.contains(r#""mode":"all-targets""#));
        assert!(serialized.contains(r#""theme":"dark""#));
        assert!(serialized.contains(r#""autostart":true"#));
        assert!(serialized.contains(r#""autostart_minimized":true"#));

        let toggled_theme = cfg.theme.toggle();
        assert_eq!(toggled_theme, AppTheme::Light);
        assert_eq!(toggled_theme.toggle(), AppTheme::Dark);
        let light_cfg = AppConfig {
            theme: AppTheme::Light,
            ..cfg
        };
        let light_json = serde_json::to_string(&light_cfg).unwrap();
        assert!(light_json.contains(r#""theme":"light""#));
        let deserialized_light: AppConfig = serde_json::from_str(&light_json).unwrap();
        assert_eq!(deserialized_light.theme, AppTheme::Light);

        assert_eq!(CloseBehavior::Tray.label(), "Thu nhỏ vào Khay (Tray icon)");
        assert_eq!(CloseBehavior::Close.label(), "Thoát ứng dụng (Close)");
        assert!(CloseBehavior::Tray.description().contains("ẩn vào khay"));
        assert!(CloseBehavior::Close.description().contains("tắt ứng dụng"));

        assert_eq!(DateFilterPreset::AllTime.label(), "Từ trước đến nay");
    }

    #[test]
    fn test_barbarian_resource_conversion_and_totals() {
        use super::*;

        let rec = BattleRecord {
            filename: "mail1".into(),
            mail_id: "1".into(),
            battle_type: "barbarian".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Dã man Cấp 25".into(),
            target_level: "".into(),
            talent_add: 0,
            pos_x: 100,
            pos_y: 200,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![
                ItemDrop {
                    itype: 2,
                    sub_type: 141,
                    value: 10,
                    pic: "".into(),
                    name_vi: "Thực phẩm 1.000".into(),
                    name_en: "1,000 Food".into(),
                    category: "Tài nguyên".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 142,
                    value: 20,
                    pic: "".into(),
                    name_vi: "Gỗ 1.000".into(),
                    name_en: "1,000 Wood".into(),
                    category: "Tài nguyên".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 143,
                    value: 30,
                    pic: "".into(),
                    name_vi: "Đá 750".into(),
                    name_en: "750 Stone".into(),
                    category: "Tài nguyên".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 144,
                    value: 40,
                    pic: "".into(),
                    name_vi: "Vàng 500".into(),
                    name_en: "500 Gold".into(),
                    category: "Tài nguyên".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 7005,
                    value: 50,
                    pic: "".into(),
                    name_vi: "Gói C Cấp 1".into(),
                    name_en: "Resource Pack C".into(),
                    category: "Tài nguyên".into(),
                    sprites: vec![],
                },
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let res = rec.total_resources_breakdown();
        assert_eq!(res.food_val, 10_000);
        assert_eq!(res.food_packs, 10);

        assert_eq!(res.wood_val, 20_000);
        assert_eq!(res.wood_packs, 20);

        assert_eq!(res.stone_val, 22_500);
        assert_eq!(res.stone_packs, 30);

        assert_eq!(res.gold_val, 20_000);
        assert_eq!(res.gold_packs, 40);

        assert_eq!(res.choice_val, 0);
        assert_eq!(res.choice_packs, 50);

        assert_eq!(res.total_rss_val(), 72_500);
        assert_eq!(rec.total_resource_value(), 72_500);

        assert_eq!(format_in_millions_vietnamese(16_344_000), "16.34M");
        assert_eq!(format_in_millions_vietnamese(1_200_000_000), "1.20 tỷ");
        assert_eq!(format_in_millions_vietnamese(500_000), "500.0k");

        assert_eq!(get_item_converted_display(2, 141, 16344), Some("16.34M Ngô".into()));
        assert_eq!(get_item_converted_display(2, 142, 15908), Some("15.91M Gỗ".into()));
        assert_eq!(get_item_converted_display(2, 143, 15015), Some("11.26M Đá".into()));
        assert_eq!(get_item_converted_display(2, 144, 14920), Some("7.46M Vàng".into()));
        assert_eq!(get_item_converted_display(2, 7005, 50), Some("50 gói".into()));
        assert_eq!(get_item_converted_display(2, 130, 10), Some("10,000 EXP".into()));

        let mats = MaterialTotals {
            leather_normal: 84,
            leather_advanced: 3,
            iron_normal: 87,
            iron_advanced: 6,
            ebony_normal: 89,
            bone_normal: 41,
            bone_advanced: 4,
            ..Default::default()
        };
        assert_eq!(mats.leather_total_converted(), 96);
        assert_eq!(mats.iron_total_converted(), 111);
        assert_eq!(mats.ebony_total_converted(), 89);
        assert_eq!(mats.bone_total_converted(), 57);

        assert_eq!(mats.total_normal(), 84 + 87 + 89 + 41);
        assert_eq!(mats.total_advanced(), 3 + 6 + 4);
        assert_eq!(mats.total_pieces(), 84 + 3 + 87 + 6 + 89 + 41 + 4);
        assert_eq!(mats.total_converted_normal(), 96 + 111 + 89 + 57);

        let ap = ApTotals {
            ap_50: 14,
            ap_100: 7,
            ..Default::default()
        };
        assert_eq!(ap.total_bottles(), 21);
        assert_eq!(ap.total_ap_points(), 14 * 50 + 7 * 100);

        assert_eq!(AppTheme::Dark.label(), "Giao diện: Tối");
        assert_eq!(AppTheme::Light.label(), "Giao diện: Sáng");
    }

    #[test]
    fn test_exp_book_level_3_value_1000() {
        assert_eq!(get_item_conversion(2, 130), ConvertedValue::Exp(1_000));
        assert_eq!(get_item_converted_display(2, 130, 1), Some("1,000 EXP".into()));
        assert_eq!(get_item_converted_display(2, 130, 50), Some("50,000 EXP".into()));
        assert_eq!(get_item_converted_display(2, 130, 100), Some("0.10M EXP".into()));
        assert_eq!(get_item_converted_display(2, 130, 1_000), Some("1.00M EXP".into()));
    }

    #[test]
    fn test_resource_pack_c_no_fixed_value_only_quantity() {
        assert_eq!(get_item_conversion(2, 7005), ConvertedValue::Resource { kind: ResourceKind::ChoicePack, multiplier: 0 });
        assert_eq!(get_item_conversion(2, 7006), ConvertedValue::Resource { kind: ResourceKind::ChoicePack, multiplier: 0 });
        assert_eq!(get_item_converted_display(2, 7005, 120), Some("120 gói".into()));
        assert_eq!(get_item_converted_display(2, 7006, 45), Some("45 gói".into()));

        let res = ResourceTotals {
            food_val: 100_000,
            wood_val: 200_000,
            choice_packs: 50,
            choice_val: 0,
            ..Default::default()
        };
        assert_eq!(res.total_rss_val(), 300_000);
        assert_eq!(res.choice_packs, 50);
    }

    #[test]
    fn test_standard_resource_pack_conversions() {
        assert_eq!(get_item_conversion(2, 141), ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 1_000 });
        assert_eq!(get_item_conversion(2, 2), ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 50_000 });
        assert_eq!(get_item_conversion(2, 3), ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 150_000 });
        assert_eq!(get_item_conversion(2, 4), ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 500_000 });
        assert_eq!(get_item_conversion(2, 5), ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 1_500_000 });
        assert_eq!(get_item_conversion(2, 6), ConvertedValue::Resource { kind: ResourceKind::Food, multiplier: 5_000_000 });

        assert_eq!(get_item_conversion(2, 142), ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 1_000 });
        assert_eq!(get_item_conversion(2, 8), ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 50_000 });
        assert_eq!(get_item_conversion(2, 9), ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 150_000 });
        assert_eq!(get_item_conversion(2, 10), ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 500_000 });
        assert_eq!(get_item_conversion(2, 11), ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 1_500_000 });
        assert_eq!(get_item_conversion(2, 12), ConvertedValue::Resource { kind: ResourceKind::Wood, multiplier: 5_000_000 });

        assert_eq!(get_item_conversion(2, 143), ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 750 });
        assert_eq!(get_item_conversion(2, 14), ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 37_500 });
        assert_eq!(get_item_conversion(2, 15), ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 112_500 });
        assert_eq!(get_item_conversion(2, 16), ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 375_000 });
        assert_eq!(get_item_conversion(2, 17), ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 1_125_000 });
        assert_eq!(get_item_conversion(2, 18), ConvertedValue::Resource { kind: ResourceKind::Stone, multiplier: 3_750_000 });

        assert_eq!(get_item_conversion(2, 144), ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 500 });
        assert_eq!(get_item_conversion(2, 21), ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 50_000 });
        assert_eq!(get_item_conversion(2, 22), ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 200_000 });
        assert_eq!(get_item_conversion(2, 23), ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 600_000 });
        assert_eq!(get_item_conversion(2, 24), ConvertedValue::Resource { kind: ResourceKind::Gold, multiplier: 2_000_000 });
    }

    #[test]
    fn test_all_speedups_and_gems_conversions() {
        assert_eq!(get_item_conversion(2, 34), ConvertedValue::Speedup { category: "Đa Năng", minutes: 1 });
        assert_eq!(get_item_conversion(2, 58), ConvertedValue::Speedup { category: "Đa Năng", minutes: 5 });
        assert_eq!(get_item_conversion(2, 35), ConvertedValue::Speedup { category: "Đa Năng", minutes: 15 });
        assert_eq!(get_item_conversion(2, 60), ConvertedValue::Speedup { category: "Đa Năng", minutes: 30 });
        assert_eq!(get_item_conversion(2, 36), ConvertedValue::Speedup { category: "Đa Năng", minutes: 60 });
        assert_eq!(get_item_conversion(2, 37), ConvertedValue::Speedup { category: "Đa Năng", minutes: 180 });
        assert_eq!(get_item_conversion(2, 38), ConvertedValue::Speedup { category: "Đa Năng", minutes: 480 });
        assert_eq!(get_item_conversion(2, 39), ConvertedValue::Speedup { category: "Đa Năng", minutes: 900 });
        assert_eq!(get_item_conversion(2, 40), ConvertedValue::Speedup { category: "Đa Năng", minutes: 1440 });
        assert_eq!(get_item_conversion(2, 41), ConvertedValue::Speedup { category: "Đa Năng", minutes: 4320 });

        assert_eq!(get_item_conversion(2, 65), ConvertedValue::Speedup { category: "Xây Dựng", minutes: 30 });
        assert_eq!(get_item_conversion(2, 45), ConvertedValue::Other);
        assert_eq!(get_item_conversion(2, 47), ConvertedValue::Other);
        assert_eq!(get_item_conversion(2, 48), ConvertedValue::Other);

        assert_eq!(get_item_conversion(2, 84), ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 15 });
        assert_eq!(get_item_conversion(2, 85), ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 30 });
        assert_eq!(get_item_conversion(2, 86), ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 60 });
        assert_eq!(get_item_conversion(2, 87), ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 180 });
        assert_eq!(get_item_conversion(2, 88), ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 480 });
        assert_eq!(get_item_conversion(2, 89), ConvertedValue::Speedup { category: "Nghiên Cứu", minutes: 900 });

        assert_eq!(get_item_conversion(2, 71), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 1 });
        assert_eq!(get_item_conversion(2, 72), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 5 });
        assert_eq!(get_item_conversion(2, 74), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 15 });
        assert_eq!(get_item_conversion(2, 76), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 60 });
        assert_eq!(get_item_conversion(2, 77), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 180 });
        assert_eq!(get_item_conversion(2, 78), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 480 });
        assert_eq!(get_item_conversion(2, 79), ConvertedValue::Speedup { category: "Huấn Luyện", minutes: 900 });

        assert_eq!(get_item_conversion(2, 92), ConvertedValue::Speedup { category: "Chữa Lành", minutes: 5 });
        assert_eq!(get_item_conversion(2, 94), ConvertedValue::Speedup { category: "Chữa Lành", minutes: 15 });
        assert_eq!(get_item_conversion(2, 96), ConvertedValue::Speedup { category: "Chữa Lành", minutes: 60 });
        assert_eq!(get_item_conversion(2, 97), ConvertedValue::Speedup { category: "Chữa Lành", minutes: 180 });
        assert_eq!(get_item_conversion(2, 98), ConvertedValue::Speedup { category: "Chữa Lành", minutes: 480 });
        assert_eq!(get_item_conversion(2, 99), ConvertedValue::Speedup { category: "Chữa Lành", minutes: 900 });

        assert_eq!(get_item_conversion(2, 32), ConvertedValue::Gem(2_000));
    }

    #[test]
    fn test_tomes_of_knowledge_and_talent_reset() {
        assert_eq!(get_item_conversion(2, 131), ConvertedValue::Other);

        assert_eq!(get_item_conversion(2, 128), ConvertedValue::Exp(100));
        assert_eq!(get_item_conversion(2, 129), ConvertedValue::Exp(500));
        assert_eq!(get_item_conversion(2, 130), ConvertedValue::Exp(1_000));
        assert_eq!(get_item_conversion(2, 147), ConvertedValue::Exp(10_000));
        assert_eq!(get_item_conversion(2, 148), ConvertedValue::Exp(50_000));
        assert_eq!(get_item_conversion(2, 149), ConvertedValue::Exp(200_000));
        assert_eq!(get_item_conversion(2, 150), ConvertedValue::Exp(500_000));
    }

    #[test]
    fn test_barbarian_speedup_calculation() {
        let rec = BattleRecord {
            filename: "barb_spd".into(),
            mail_id: "barb1".into(),
            battle_type: "barbarian".into(),
            time_raw: 12345,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Dã Man Cấp 45".into(),
            target_level: "45".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![
                ItemDrop {
                    itype: 2,
                    sub_type: 34,
                    value: 15,
                    pic: "".into(),
                    name_vi: "Tăng tốc 1 phút".into(),
                    name_en: "1-Minute Speedup".into(),
                    category: "Tăng Tốc".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 71,
                    value: 20,
                    pic: "".into(),
                    name_vi: "Tăng tốc huấn luyện 1 phút".into(),
                    name_en: "1-Minute Training Speedup".into(),
                    category: "Tăng Tốc".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 92,
                    value: 4,
                    pic: "".into(),
                    name_vi: "Tăng tốc chữa lành 5 phút".into(),
                    name_en: "5-Minute Healing Speedup".into(),
                    category: "Tăng Tốc".into(),
                    sprites: vec![],
                },
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        assert_eq!(rec.univ_speedup_minutes(), 15);
        assert_eq!(rec.training_speedup_minutes(), 20);
        assert_eq!(rec.heal_speedup_minutes(), 20);
        assert_eq!(rec.total_speedup_minutes(), 55);
    }

    #[test]
    fn test_gem_node_conversion() {
        assert_eq!(get_item_conversion(1, 5), ConvertedValue::Gem(1));
    }

    #[test]
    fn test_battle_record_target_level_serde_backward_compat() {
        let legacy_json = r#"{
            "filename": "test.mail",
            "mail_id": "12345",
            "battle_type": "motte",
            "time_raw": 1000,
            "time_utc": "2026-10-23 00:00:00 UTC",
            "time_vn": "2026-10-23 07:00:00",
            "target": "Motte 25",
            "motte_level": "25",
            "pos_x": 100,
            "pos_y": 200,
            "damage_pct": 100,
            "plunder_tier": 1,
            "items": []
        }"#;
        let rec: BattleRecord = serde_json::from_str(legacy_json).expect("Must deserialize legacy motte_level");
        assert_eq!(rec.target_level, "25");
        assert_eq!(rec.talent_add, 0);
    }

    #[test]
    fn test_filter_mode_gathering() {
        assert_eq!(FilterMode::from_str_loose("gathering"), FilterMode::Gathering);
        assert_eq!(FilterMode::from_str_loose("gather"), FilterMode::Gathering);
        assert_eq!(FilterMode::from_str_loose("rss"), FilterMode::Gathering);
        assert_eq!(FilterMode::Gathering.as_str(), "gathering");
        assert!(FilterMode::Gathering.matches("gathering"));
        assert!(!FilterMode::Gathering.matches("motte"));
        assert!(!FilterMode::AllTargets.matches("gathering"));
        assert!(FilterMode::AllRewards.matches("gathering"));
    }

    #[test]
    fn test_app_language_serde_and_default() {
        assert_eq!(AppLanguage::default(), AppLanguage::Vietnamese);

        let vi_json = r#""vi""#;
        let en_json = r#""en""#;
        assert_eq!(serde_json::from_str::<AppLanguage>(vi_json).unwrap(), AppLanguage::Vietnamese);
        assert_eq!(serde_json::from_str::<AppLanguage>(en_json).unwrap(), AppLanguage::English);

        assert_eq!(serde_json::to_string(&AppLanguage::Vietnamese).unwrap(), r#""vi""#);
        assert_eq!(serde_json::to_string(&AppLanguage::English).unwrap(), r#""en""#);

        assert_eq!(AppLanguage::Vietnamese.to_string(), "Tiếng Việt");
        assert_eq!(AppLanguage::English.to_string(), "English");
    }

    #[test]
    fn test_app_config_language_persistence() {
        let legacy_config = r#"{
            "close_behavior": "tray",
            "speedup_unit": "minutes",
            "theme": "dark",
            "autostart": false,
            "autostart_minimized": true
        }"#;
        let cfg: AppConfig = serde_json::from_str(legacy_config).expect("Must deserialize legacy config without language");
        assert_eq!(cfg.language, AppLanguage::Vietnamese);

        let en_config = r#"{
            "language": "en"
        }"#;
        let cfg_en: AppConfig = serde_json::from_str(en_config).expect("Must deserialize config with en");
        assert_eq!(cfg_en.language, AppLanguage::English);
    }

    #[test]
    fn test_item_drop_display_name_bilingual() {
        let item_with_both = ItemDrop {
            itype: 1,
            sub_type: 9,
            value: 100,
            pic: "".into(),
            name_vi: "Pha Lê".into(),
            name_en: "Crystal".into(),
            category: "Pha Lê".into(),
            sprites: vec![],
        };
        assert_eq!(item_with_both.display_name(AppLanguage::Vietnamese), "Pha Lê");
        assert_eq!(item_with_both.display_name(AppLanguage::English), "Crystal");

        let item_vi_only = ItemDrop {
            itype: 2,
            sub_type: 9999,
            value: 1,
            pic: "".into(),
            name_vi: "Vật phẩm lạ".into(),
            name_en: "".into(),
            category: "Khác".into(),
            sprites: vec![],
        };
        assert_eq!(item_vi_only.display_name(AppLanguage::Vietnamese), "Vật phẩm lạ");
        assert_eq!(item_vi_only.display_name(AppLanguage::English), "Vật phẩm lạ");

        let gather_food = ItemDrop {
            itype: 1,
            sub_type: 1,
            value: 1000,
            pic: "".into(),
            name_vi: "Thực phẩm".into(),
            name_en: "Food".into(),
            category: "resource".into(),
            sprites: vec![],
        };
        assert_eq!(gather_food.display_name(AppLanguage::Vietnamese), "Thực phẩm");
        assert_eq!(gather_food.display_name(AppLanguage::English), "Food");

        let legacy_gather_wood = ItemDrop {
            itype: 1,
            sub_type: 2,
            value: 2000,
            pic: "".into(),
            name_vi: "Gỗ".into(),
            name_en: "Gỗ".into(),
            category: "resource".into(),
            sprites: vec![],
        };
        assert_eq!(legacy_gather_wood.display_name(AppLanguage::Vietnamese), "Gỗ");
        assert_eq!(legacy_gather_wood.display_name(AppLanguage::English), "Wood");

        let gather_stat = ItemStat {
            itype: 1,
            sub_type: 3,
            name_vi: "Đá".into(),
            name_en: "Đá".into(),
            category: "resource".into(),
            sprites: vec![],
            pic: "".into(),
            total_quantity: 5000,
            battle_count: 1,
            max_in_battle: 5000,
            min_in_battle: 5000,
            avg_per_battle: 5000.0,
            by_battle_type: HashMap::new(),
        };
        assert_eq!(gather_stat.display_name(AppLanguage::Vietnamese), "Đá");
        assert_eq!(gather_stat.display_name(AppLanguage::English), "Stone");
    }

    #[test]
    fn test_battle_record_display_target_bilingual() {
        let mut rec = BattleRecord {
            filename: "test.mail".into(),
            mail_id: "1".into(),
            battle_type: "fort".into(),
            time_raw: 0,
            time_utc: "".into(),
            time_vn: "".into(),
            target: "Pháo Đài Cấp 10".into(),
            target_level: "10".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };
        assert_eq!(rec.display_target(AppLanguage::Vietnamese), "Pháo Đài Cấp 10");
        assert_eq!(rec.display_target(AppLanguage::English), "Barbarian Fort Level 10");

        rec.battle_type = "barbarian".into();
        rec.target = "Dã Man Cấp 47-52 (x27)".into();
        rec.target_level = "47-52".into();
        assert_eq!(rec.display_target(AppLanguage::Vietnamese), "Lvl 47-52 English Soldiers (x27)");
        assert_eq!(rec.display_target(AppLanguage::English), "Lvl 47-52 English Soldiers (x27)");

        rec.battle_type = "motte".into();
        rec.target = "Motte 13".into();
        rec.target_level = "13".into();
        assert_eq!(rec.display_target(AppLanguage::Vietnamese), "Motte 13");
        assert_eq!(rec.display_target(AppLanguage::English), "Motte 13");

        rec.battle_type = "gathering".into();
        rec.target = "Mỏ Đá Cấp 6 tại X:120 Y:340".into();
        rec.target_level = "6".into();
        assert_eq!(rec.display_target(AppLanguage::Vietnamese), "Mỏ Đá Cấp 6 tại X:120 Y:340");
        assert_eq!(rec.display_target(AppLanguage::English), "Stone Deposit Level 6 at X:120 Y:340");

        rec.target = "Mỏ Thực phẩm Cấp 5".into();
        rec.target_level = "5".into();
        assert_eq!(rec.display_target(AppLanguage::English), "Cropland Level 5");

        rec.target = "Mỏ Gỗ Cấp 4".into();
        rec.target_level = "4".into();
        assert_eq!(rec.display_target(AppLanguage::English), "Logging Camp Level 4");

        rec.target = "Mỏ Vàng Cấp 5".into();
        rec.target_level = "5".into();
        assert_eq!(rec.display_target(AppLanguage::English), "Gold Deposit Level 5");

        rec.target = "Mỏ Đá quý Cấp 2".into();
        rec.target_level = "2".into();
        assert_eq!(rec.display_target(AppLanguage::English), "Gem Deposit Level 2");

        rec.target = "Mỏ Thu Thập Cấp 3".into();
        rec.target_level = "3".into();
        assert_eq!(rec.display_target(AppLanguage::English), "Resource Tile Level 3");

        rec.battle_type = "reward".into();
        rec.target = "Phần thưởng".into();
        rec.target_level = "".into();
        assert_eq!(rec.display_target(AppLanguage::Vietnamese), "Phần thưởng");
        assert_eq!(rec.display_target(AppLanguage::English), "Reward");
    }

    #[test]
    fn test_format_in_millions_bilingual() {
        assert_eq!(format_in_millions(1_500_000_000, AppLanguage::Vietnamese), "1.50 tỷ");
        assert_eq!(format_in_millions(1_500_000_000, AppLanguage::English), "1.50B");

        assert_eq!(format_in_millions(25_000_000, AppLanguage::Vietnamese), "25.00M");
        assert_eq!(format_in_millions(25_000_000, AppLanguage::English), "25.00M");

        assert_eq!(format_in_millions(12_500, AppLanguage::Vietnamese), "12.5k");
        assert_eq!(format_in_millions(12_500, AppLanguage::English), "12.5k");

        assert_eq!(format_in_millions(450, AppLanguage::Vietnamese), "450");
        assert_eq!(format_in_millions(450, AppLanguage::English), "450");
    }

    #[test]
    fn test_get_item_converted_display_for_lang_bilingual() {
        assert_eq!(
            get_item_converted_display_for_lang(2, 7005, 12, AppLanguage::Vietnamese),
            Some("12 gói".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(2, 7005, 12, AppLanguage::English),
            Some("12 packs".to_string())
        );

        assert_eq!(
            get_item_converted_display_for_lang(2, 2, 10, AppLanguage::Vietnamese),
            Some("0.50M Ngô".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(2, 2, 10, AppLanguage::English),
            Some("0.50M Food".to_string())
        );

        assert_eq!(
            get_item_converted_display_for_lang(2, 8, 20, AppLanguage::Vietnamese),
            Some("1.00M Gỗ".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(2, 8, 20, AppLanguage::English),
            Some("1.00M Wood".to_string())
        );

        assert_eq!(
            get_item_converted_display_for_lang(2, 58, 3, AppLanguage::Vietnamese),
            Some("15p".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(2, 58, 3, AppLanguage::English),
            Some("15m".to_string())
        );

        assert_eq!(
            get_item_converted_display_for_lang(1, 9, 50, AppLanguage::Vietnamese),
            Some("50 Pha Lê".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(1, 9, 50, AppLanguage::English),
            Some("50 Crystals".to_string())
        );

        assert_eq!(
            get_item_converted_display_for_lang(2, 182, 4, AppLanguage::Vietnamese),
            Some("4 bình (200 AP)".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(2, 182, 4, AppLanguage::English),
            Some("4 pots (200 AP)".to_string())
        );

        assert_eq!(
            get_item_converted_display_for_lang(2, 412, 10, AppLanguage::Vietnamese),
            Some("10 Da".to_string())
        );
        assert_eq!(
            get_item_converted_display_for_lang(2, 412, 10, AppLanguage::English),
            Some("10 Leather".to_string())
        );
    }

    #[test]
    fn test_item_stat_raw_converted_value() {
        let make_item = |itype: u32, sub_type: u32, total_quantity: i64| ItemStat {
            itype,
            sub_type,
            name_vi: String::new(),
            name_en: String::new(),
            category: String::new(),
            sprites: vec![],
            pic: String::new(),
            total_quantity,
            battle_count: 1,
            max_in_battle: total_quantity,
            min_in_battle: total_quantity,
            avg_per_battle: total_quantity as f64,
            by_battle_type: HashMap::new(),
        };

        assert_eq!(make_item(2, 2, 10).raw_converted_value(), 500_000);

        assert_eq!(make_item(2, 7005, 12).raw_converted_value(), 12);

        assert_eq!(make_item(2, 58, 6).raw_converted_value(), 30);

        assert_eq!(make_item(1, 5, 20).raw_converted_value(), 20);

        assert_eq!(make_item(2, 182, 4).raw_converted_value(), 200);

        assert_eq!(make_item(2, 412, 10).raw_converted_value(), 10);

        assert_eq!(make_item(2, 130, 5).raw_converted_value(), 5_000);

        assert_eq!(make_item(1, 9, 75).raw_converted_value(), 75);
    }

    #[test]
    fn test_overlay_config_defaults_and_legacy_deserialize() {
        let legacy_json = r#"{"mail_dir":null,"mode":"all-targets","autostart":false}"#;
        let config: AppConfig = serde_json::from_str(legacy_json).expect("Must deserialize legacy config without overlay");
        assert!(!config.overlay.enabled);
        assert_eq!(config.overlay.opacity, 0.85);
        assert_eq!(config.overlay.filter, FilterMode::AllRewards);
        assert_eq!(config.overlay.text_color_hex, "#F8FAFC");
        assert_eq!(config.overlay.accent_color_hex, "#38BDF8");
    }

    #[test]
    fn test_overlay_config_position_and_sizing_defaults() {
        let legacy_json = r##"{"enabled":true,"opacity":0.8,"text_color_hex":"#FFFFFF"}"##;
        let config: OverlayConfig = serde_json::from_str(legacy_json).expect("Must parse legacy config");
        assert_eq!(config.offset_x, 16.0);
        assert_eq!(config.offset_y, 60.0);
        assert_eq!(config.width, 240.0);
        assert_eq!(config.font_size, 10.5);
    }

    #[test]
    fn test_overlay_config_custom_position_and_sizing_roundtrip() {
        let cfg = OverlayConfig {
            enabled: true,
            opacity: 0.0,
            text_color_hex: "#38BDF8".into(),
            accent_color_hex: "#38BDF8".into(),
            filter: FilterMode::AllRewards,
            offset_x: 120.0,
            offset_y: 200.0,
            width: 320.0,
            font_size: 13.0,
            ..Default::default()
        };
        let json = serde_json::to_string(&cfg).expect("Must serialize");
        let back: OverlayConfig = serde_json::from_str(&json).expect("Must deserialize");
        assert_eq!(back, cfg);
    }

    #[test]
    fn test_overlay_config_fade_defaults_and_roundtrip() {
        let cfg = OverlayConfig {
            fade_timeout_secs: 45,
            fade_style: OverlayFadeStyle::Hide,
            fade_dim_opacity: 0.35,
            ..Default::default()
        };
        let json = serde_json::to_string(&cfg).expect("Must serialize");
        let back: OverlayConfig = serde_json::from_str(&json).expect("Must deserialize");
        assert_eq!(back.fade_timeout_secs, 45);
        assert_eq!(back.fade_style, OverlayFadeStyle::Hide);
        assert_eq!(back.fade_dim_opacity, 0.35);
    }

    #[test]
    fn test_overlay_config_fade_backward_compat() {
        let legacy_json = r#"{"enabled":true,"opacity":0.8}"#;
        let config: OverlayConfig = serde_json::from_str(legacy_json).expect("Must parse legacy config");
        assert_eq!(config.fade_timeout_secs, 0);
        assert_eq!(config.fade_style, OverlayFadeStyle::Dim);
        assert_eq!(config.fade_dim_opacity, 0.25);
    }

    #[test]
    fn test_overlay_display_mode_cycle() {
        assert_eq!(OverlayDisplayMode::Cards.next(), OverlayDisplayMode::MiniHud);
        assert_eq!(OverlayDisplayMode::MiniHud.next(), OverlayDisplayMode::Combined);
        assert_eq!(OverlayDisplayMode::Combined.next(), OverlayDisplayMode::Hidden);
        assert_eq!(OverlayDisplayMode::Hidden.next(), OverlayDisplayMode::Cards);
    }

    #[test]
    fn test_overlay_config_backward_compat() {
        let legacy_json = r##"{"enabled":true,"opacity":0.8,"text_color_hex":"#FFFFFF"}"##;
        let config: OverlayConfig = serde_json::from_str(legacy_json).expect("Must parse legacy config");
        assert_eq!(config.mode, OverlayDisplayMode::Cards);
        assert_eq!(config.pinned_items, default_overlay_pinned_items());
        assert!(config.hotkey_enabled);
        assert_eq!(config.card_count, 3);
    }

    #[test]
    fn test_overlay_config_serde_roundtrip() {
        let cfg = OverlayConfig {
            enabled: true,
            filter: FilterMode::Fort,
            opacity: 0.9,
            text_color_hex: "#FFFFFF".into(),
            accent_color_hex: "#F59E0B".into(),
            offset_x: 40.0,
            offset_y: 80.0,
            width: 350.0,
            font_size: 12.0,
            mode: OverlayDisplayMode::MiniHud,
            pinned_items: vec![
                PinnedItemKey::SpeedupTraining,
                PinnedItemKey::CatalogItem {
                    itype: 2,
                    isub: 130,
                    canonical_name: "Tome of Knowledge L3".into(),
                },
            ],
            hotkey_enabled: false,
            transparent_bg: true,
            fade_timeout_secs: 30,
            fade_style: OverlayFadeStyle::Dim,
            fade_dim_opacity: 0.20,
            card_count: 4,
        };
        let json = serde_json::to_string(&cfg).expect("Must serialize");
        let back: OverlayConfig = serde_json::from_str(&json).expect("Must deserialize");
        assert_eq!(back, cfg);
    }

    #[test]
    fn test_parse_hex_color() {
        assert_eq!(parse_hex_color("#FFFFFF"), Some([255, 255, 255, 255]));
        assert_eq!(parse_hex_color("#000000"), Some([0, 0, 0, 255]));
        assert_eq!(parse_hex_color("#38BDF8"), Some([0x38, 0xBD, 0xF8, 255]));
        assert_eq!(parse_hex_color("invalid"), None);
    }

    static CONFIG_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn test_app_config_atomic_save() {
        let _lock = CONFIG_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let path = AppConfig::config_path();
        let tmp_path = path.with_extension("tmp");

        struct ConfigCleanupGuard {
            path: PathBuf,
            tmp: PathBuf,
            original: Option<Vec<u8>>,
        }
        impl Drop for ConfigCleanupGuard {
            fn drop(&mut self) {
                if let Some(ref d) = self.original {
                    let _ = std::fs::write(&self.path, d);
                } else {
                    let _ = std::fs::remove_file(&self.path);
                }
                let _ = std::fs::remove_file(&self.tmp);
            }
        }

        let orig = std::fs::read(&path).ok();
        let _guard = ConfigCleanupGuard {
            path: path.clone(),
            tmp: tmp_path.clone(),
            original: orig,
        };

        let mut cfg = AppConfig::default();
        cfg.overlay.width = 1337.0;
        cfg.save();

        assert!(!tmp_path.exists(), "Temporary file .tmp must not linger after atomic save");
        assert!(path.exists(), "Target config file must exist after save");

        let loaded = AppConfig::load();
        assert_eq!(loaded.overlay.width, 1337.0);

        let mut cfg2 = loaded;
        cfg2.overlay.width = 1448.0;
        cfg2.save();

        assert!(!tmp_path.exists(), "Temporary file .tmp must not linger after atomic overwrite");
        let loaded2 = AppConfig::load();
        assert_eq!(loaded2.overlay.width, 1448.0);
    }

    #[test]
    fn test_app_config_load_tmp_fallback() {
        let _lock = CONFIG_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let path = AppConfig::config_path();
        let tmp_path = path.with_extension("tmp");

        struct ConfigCleanupGuard {
            path: PathBuf,
            tmp: PathBuf,
            original: Option<Vec<u8>>,
        }
        impl Drop for ConfigCleanupGuard {
            fn drop(&mut self) {
                if let Some(ref d) = self.original {
                    let _ = std::fs::write(&self.path, d);
                } else {
                    let _ = std::fs::remove_file(&self.path);
                }
                let _ = std::fs::remove_file(&self.tmp);
            }
        }

        let orig = std::fs::read(&path).ok();
        let _guard = ConfigCleanupGuard {
            path: path.clone(),
            tmp: tmp_path.clone(),
            original: orig,
        };

        let _ = std::fs::remove_file(&path);

        let mut tmp_cfg = AppConfig::default();
        tmp_cfg.overlay.width = 9999.0;
        let serialized = serde_json::to_string_pretty(&tmp_cfg).unwrap();
        std::fs::write(&tmp_path, serialized.as_bytes()).unwrap();

        let loaded = AppConfig::load();
        assert_eq!(loaded.overlay.width, 9999.0, "AppConfig::load must fallback to .tmp if main config missing");
    }

    #[test]
    fn test_cloud_auth_config_default_and_serde() {
        let json_str = r#"{"autostart": true, "cloud_auth": {"user_email": "test@example.com", "user_id": "uid-123", "access_token": "secret_token", "refresh_token": "secret_refresh"}}"#;
        let cfg: AppConfig = serde_json::from_str(json_str).expect("Must deserialize with cloud_auth");
        assert_eq!(cfg.cloud_auth.user_email.as_deref(), Some("test@example.com"));
        assert_eq!(cfg.cloud_auth.user_id.as_deref(), Some("uid-123"));
        assert_eq!(cfg.cloud_auth.access_token, None);
        assert_eq!(cfg.cloud_auth.refresh_token, None);
        assert!(!cfg.cloud_auth.auto_backup);
        assert!(cfg.cloud_auth.stay_login, "stay_login must default to true when missing");
    }

    #[test]
    fn test_cloud_auth_tokens_excluded_from_json_serialization() {
        let mut cfg = AppConfig::default();
        cfg.cloud_auth.access_token = Some("secret_access_jwt".to_string());
        cfg.cloud_auth.refresh_token = Some("secret_refresh_jwt".to_string());
        cfg.cloud_auth.user_email = Some("user@test.com".to_string());

        let json = serde_json::to_string(&cfg).expect("Serialization must succeed");
        assert!(!json.contains("secret_access_jwt"), "Plaintext access_token must not appear in JSON");
        assert!(!json.contains("secret_refresh_jwt"), "Plaintext refresh_token must not appear in JSON");
        assert!(json.contains("user@test.com"), "Non-secret metadata should be retained");
    }

    #[test]
    fn test_cloud_auth_stay_login_disabled_excludes_user_details() {
        let mut cfg = AppConfig::default();
        cfg.cloud_auth.user_email = Some("user@test.com".to_string());
        cfg.cloud_auth.user_id = Some("user-123".to_string());
        cfg.cloud_auth.stay_login = false;

        let prepared = cfg.prepare_for_disk();
        assert_eq!(prepared.cloud_auth.user_email, None);
        assert_eq!(prepared.cloud_auth.user_id, None);

        let json = serde_json::to_string(&prepared).expect("Serialization must succeed");
        assert!(!json.contains("user@test.com"));
        assert!(!json.contains("user-123"));
        assert!(json.contains(r#""stay_login":false"#));
    }

    #[test]
    fn test_cloud_auth_backup_schedule_config_defaults_and_clamping() {
        let legacy_json = r#"{"auto_backup":true}"#;
        let auth: CloudAuthConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(auth.backup_interval_minutes, 30);
        assert!(auth.backup_on_exit);
        assert_eq!(auth.clamped_interval_minutes(), 30);

        let auth_low = CloudAuthConfig {
            backup_interval_minutes: 2,
            ..Default::default()
        };
        assert_eq!(auth_low.clamped_interval_minutes(), 5);

        let auth_high = CloudAuthConfig {
            backup_interval_minutes: 2000,
            ..Default::default()
        };
        assert_eq!(auth_high.clamped_interval_minutes(), 1440);
    }

    #[test]
    fn test_secret_store_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rok_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("rok_config.json");

        // Both tokens
        secret_store::save_secure_tokens(&cfg_path, Some("acc_123"), Some("ref_456"));
        let (acc, ref_) = secret_store::load_secure_tokens(&cfg_path);
        assert_eq!(acc.as_deref(), Some("acc_123"));
        assert_eq!(ref_.as_deref(), Some("ref_456"));

        // Only refresh token (e.g. access expired or not yet issued)
        secret_store::save_secure_tokens(&cfg_path, None, Some("ref_789"));
        let (acc2, ref2) = secret_store::load_secure_tokens(&cfg_path);
        assert_eq!(acc2, None);
        assert_eq!(ref2.as_deref(), Some("ref_789"));

        // Only access token
        secret_store::save_secure_tokens(&cfg_path, Some("acc_999"), None);
        let (acc3, ref3) = secret_store::load_secure_tokens(&cfg_path);
        assert_eq!(acc3.as_deref(), Some("acc_999"));
        assert_eq!(ref3, None);

        // Neither (clears file)
        secret_store::save_secure_tokens(&cfg_path, None, None);
        let (acc4, ref4) = secret_store::load_secure_tokens(&cfg_path);
        assert_eq!(acc4, None);
        assert_eq!(ref4, None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_user_cloud_settings_extract_and_apply() {
        let mut cfg = AppConfig::default();
        cfg.main_account_uids = vec!["111111".to_string(), "222222".to_string()];
        cfg.speedup_unit = SpeedupUnit::Hours;
        cfg.theme = AppTheme::Light;
        cfg.language = AppLanguage::English;

        let cloud_settings = cfg.extract_cloud_settings();
        assert_eq!(cloud_settings.main_account_uids, vec!["111111", "222222"]);
        assert_eq!(cloud_settings.speedup_unit, Some(SpeedupUnit::Hours));
        assert_eq!(cloud_settings.theme, Some(AppTheme::Light));
        assert_eq!(cloud_settings.language, Some(AppLanguage::English));

        let mut other_cfg = AppConfig::default();
        assert!(other_cfg.apply_cloud_settings(&cloud_settings));
        assert_eq!(other_cfg.main_account_uids, vec!["111111", "222222"]);
        assert_eq!(other_cfg.speedup_unit, SpeedupUnit::Hours);
        assert_eq!(other_cfg.theme, AppTheme::Light);
        assert_eq!(other_cfg.language, AppLanguage::English);

        // Applying same settings again returns false
        assert!(!other_cfg.apply_cloud_settings(&cloud_settings));
    }

    #[test]
    fn test_kp_calculation_across_tiers() {
        assert_eq!(calculate_kill_points(0, 0, 0, 0, 0), 0.0);
        assert_eq!(calculate_kill_points(5, 0, 0, 0, 0), 1.0);
        assert_eq!(calculate_kill_points(0, 10, 0, 0, 0), 20.0);
        assert_eq!(calculate_kill_points(0, 0, 10, 0, 0), 40.0);
        assert_eq!(calculate_kill_points(0, 0, 0, 100, 0), 1000.0);
        assert_eq!(calculate_kill_points(0, 0, 0, 0, 50), 1000.0);
        assert_eq!(calculate_kill_points(10, 5, 5, 10, 5), 2.0 + 10.0 + 20.0 + 100.0 + 100.0);
    }

    #[test]
    fn test_troop_combat_stats_trade_ratio_and_keys() {
        let mut stats = TroopCombatStats {
            primary_commander_id: 101,
            primary_commander_name: "Scipio".to_string(),
            secondary_commander_id: 102,
            secondary_commander_name: "Liu Che".to_string(),
            kp_gained: 150_000.0,
            kp_lost: 100_000.0,
            ..Default::default()
        };
        assert_eq!(stats.troop_key(), "cmdr_101_102");
        assert_eq!(stats.display_pair_name(), "Scipio / Liu Che");
        assert_eq!(stats.trade_ratio_pct(), 150.0);

        // Zero KP lost with positive KP gained (zero casualties taken)
        stats.kp_lost = 0.0;
        assert_eq!(stats.trade_ratio_pct(), 100.0);

        // Both zero
        stats.kp_gained = 0.0;
        assert_eq!(stats.trade_ratio_pct(), 100.0);

        // Single commander fallback
        let solo = TroopCombatStats {
            primary_commander_id: 205,
            primary_commander_name: "Zhuge Liang".to_string(),
            secondary_commander_id: 0,
            secondary_commander_name: String::new(),
            kp_gained: 50_000.0,
            kp_lost: 80_000.0,
            dead_dealt: 500,
            severely_wounded_dealt: 1500,
            dead_taken: 200,
            severely_wounded_taken: 800,
            ..Default::default()
        };
        assert_eq!(solo.display_pair_name(), "Zhuge Liang");
        assert_eq!(solo.kills_dealt(), 2000);
        assert_eq!(solo.kills_taken(), 1000);
        assert_eq!(solo.trade_ratio_pct(), 200.0);
    }

    #[test]
    fn test_filter_mode_pvp() {
        assert_eq!(FilterMode::from_str_loose("pvp"), FilterMode::PvP);
        assert_eq!(FilterMode::from_str_loose("combat"), FilterMode::PvP);
        assert_eq!(FilterMode::PvP.as_str(), "pvp");
        assert!(FilterMode::PvP.matches("pvp"));
        assert!(!FilterMode::PvP.matches("barbarian"));
        assert!(!FilterMode::AllRewards.matches("pvp"));
    }

    #[test]
    fn test_get_time_healing_cost_in_game_formula() {
        // In-game benchmark from user:
        // 17,420 T5 troops with 110% healing speed bonus calculates to 33,181 seconds (9h 13m 1s).
        // After applying 30 alliance helps, applyHelp() reduces it to 24,544 seconds (6h 49m 4s).
        // Alliance helps are limited to 30 max.

        // Before helps (help_count = 0)
        let time_before = get_time(17420, 4, 1.10, 0);
        let rounded_before = time_before.round() as u64;
        assert_eq!(rounded_before, 33181);
        assert_eq!(rounded_before / 3600, 9);
        assert_eq!((rounded_before % 3600) / 60, 13);
        assert_eq!(rounded_before % 60, 1);

        // After 30 alliance helps (help_count = 30)
        let time_after = get_time(17420, 4, 1.10, 30);
        let rounded_after = time_after.round() as u64;
        assert_eq!(rounded_after, 24544);
        assert_eq!(rounded_after / 3600, 6);
        assert_eq!((rounded_after % 3600) / 60, 49);
        assert_eq!(rounded_after % 60, 4);

        // Capped at 30: 50 helps gives the exact same result as 30
        let time_capped = get_time(17420, 4, 1.10, 50);
        assert_eq!(time_capped.round() as u64, 24544);

        // 1 troop edge case
        assert_eq!(get_time(1, 4, 1.10, 0), 3.0);
        assert_eq!(get_time(1, 4, 1.10, 30), 0.0);

        // Small batch where 0.01 * final_healing_time < 180s:
        // 200 T4 troops @ 1.10 bonus: 200 * 3 / 2.10 = 285.71s
        // 30 helps = 30 * 180s = 5,400s deduction -> covers all (0s)
        assert_eq!(get_time(200, 3, 1.10, 30), 0.0);
        assert!((get_time(200, 3, 1.10, 0) - (600.0 / 2.10)).abs() < 1e-4);

        // Test via BattleRecord::compute_healing_cost
        let rec = BattleRecord {
            severely_wounded_taken: 17420,
            power_lost: 17420 * 10, // 10 power per T5 -> 100% T5
            primary_commander_id: 8,
            ..Default::default()
        };
        let cost_with_helps = rec.compute_healing_cost(1.10, 30, 0);
        assert_eq!(cost_with_helps.base_healing_time_secs.round() as u64, 69680);
        assert_eq!(cost_with_helps.buffed_healing_time_secs.round() as u64, 33181);
        assert_eq!(cost_with_helps.final_healing_time_secs.round() as u64, 24544);

        let cost_no_helps = rec.compute_healing_cost(1.10, 0, 0);
        assert_eq!(cost_no_helps.final_healing_time_secs.round() as u64, 33181);
    }

    #[test]
    fn test_lvl2_resource_pack_breakdown() {
        assert_eq!(calculate_lvl2_resource_pack_breakdown(0), (0, 0, 0, 0, 0));
        assert_eq!(calculate_lvl2_resource_pack_breakdown(-5), (0, 0, 0, 0, 0));
        
        // 1 pack: 10,000 Food
        assert_eq!(calculate_lvl2_resource_pack_breakdown(1), (10_000, 0, 0, 0, 10_000));
        
        // 2 packs: 10k Food + 10k Wood
        assert_eq!(calculate_lvl2_resource_pack_breakdown(2), (10_000, 10_000, 0, 0, 20_000));
        
        // 3 packs: 10k Food + 10k Wood + 7.5k Stone
        assert_eq!(calculate_lvl2_resource_pack_breakdown(3), (10_000, 10_000, 7_500, 0, 27_500));
        
        // 4 packs: 10k Food + 10k Wood + 7.5k Stone + 5k Gold = 32.5k total
        assert_eq!(calculate_lvl2_resource_pack_breakdown(4), (10_000, 10_000, 7_500, 5_000, 32_500));
        
        // 5 packs: 20k Food + 10k Wood + 7.5k Stone + 5k Gold = 42.5k total
        assert_eq!(calculate_lvl2_resource_pack_breakdown(5), (20_000, 10_000, 7_500, 5_000, 42_500));
        
        // 8 packs: 2 full cycles (20k Food, 20k Wood, 15k Stone, 10k Gold = 65k total)
        assert_eq!(calculate_lvl2_resource_pack_breakdown(8), (20_000, 20_000, 15_000, 10_000, 65_000));

        // 10 packs: 2 full cycles + 2 rem (30k Food, 30k Wood, 15k Stone, 10k Gold = 85k total)
        assert_eq!(calculate_lvl2_resource_pack_breakdown(10), (30_000, 30_000, 15_000, 10_000, 85_000));
    }
}
