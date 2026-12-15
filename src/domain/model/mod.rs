pub mod combat;
pub mod config;
pub mod records;

#[cfg(test)]
mod tests;

pub use combat::*;
pub use config::*;
pub use records::*;

use serde::{Deserialize, Serialize};

pub fn format_num<T: std::fmt::Display>(n: T) -> String {
    let s = n.to_string();
    let (is_neg, raw) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.as_str()),
    };
    let (int_part, frac_part) = match raw.split_once('.') {
        Some((int_p, frac_p)) => (int_p, Some(frac_p)),
        None => (raw, None),
    };
    let len = int_part.chars().count();
    let mut res = String::with_capacity(s.len() + len / 3 + 1);
    if is_neg {
        res.push('-');
    }
    for (i, c) in int_part.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            res.push(',');
        }
        res.push(c);
    }
    if let Some(frac) = frac_part {
        res.push('.');
        res.push_str(frac);
    }
    res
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

    pub fn label(&self, lang: AppLanguage) -> &'static str {
        match (self, lang) {
            (FilterMode::AllTargets, AppLanguage::Vietnamese) => "Tất cả (Motte, Pháo Đài, Dã Man)",
            (FilterMode::AllTargets, AppLanguage::English) => "All Targets (Motte, Fort, Barbarian)",
            (FilterMode::Motte, AppLanguage::Vietnamese) => "Chỉ Motte (Motte Destroyed)",
            (FilterMode::Motte, AppLanguage::English) => "Motte Only",
            (FilterMode::Fort, AppLanguage::Vietnamese) => "Chỉ Pháo Đài (Barbarian Forts)",
            (FilterMode::Fort, AppLanguage::English) => "Barbarian Forts Only",
            (FilterMode::Barbarian, AppLanguage::Vietnamese) => "Chỉ Dã Man (Normal Barbarians)",
            (FilterMode::Barbarian, AppLanguage::English) => "Normal Barbarians Only",
            (FilterMode::AllForts, AppLanguage::Vietnamese) => "Cả Motte & Pháo Đài",
            (FilterMode::AllForts, AppLanguage::English) => "Both Motte & Forts",
            (FilterMode::AllRewards, AppLanguage::Vietnamese) => "Tất cả thư có quà (All Loot)",
            (FilterMode::AllRewards, AppLanguage::English) => "All Loot Reports",
            (FilterMode::Gathering, AppLanguage::Vietnamese) => "Chỉ Thu Thập (Gathering)",
            (FilterMode::Gathering, AppLanguage::English) => "Gathering Only",
            (FilterMode::PvP, AppLanguage::Vietnamese) => "Chiến Đấu PvP (PvP Battles)",
            (FilterMode::PvP, AppLanguage::English) => "PvP Battles",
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
