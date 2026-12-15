use serde::{Deserialize, Serialize};

use super::{is_false, is_zero};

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
        parse_commanders_yaml(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/commanders.yaml")))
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
        parse_commanders_yaml(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/commanders.yaml")))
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
            .unwrap_or_else(|| include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/npc.yaml")).to_string());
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
