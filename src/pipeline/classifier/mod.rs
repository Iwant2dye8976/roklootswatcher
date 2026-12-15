pub mod pvp;

#[cfg(test)]
mod tests;

pub use pvp::extract_pvp_battle_details;

use std::collections::HashMap;
use std::sync::LazyLock;
use chrono::{DateTime, Duration};
use regex::Regex;

use crate::lilith_stream::LilithValue;
use crate::loot_catalog::LootCatalog;
use crate::model::{BattleRecord, ItemDrop};

static HTML_TAG_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
static LEVEL_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:level\s*(\d+)|cấp\s*(?:độ\s*)?(\d+))").unwrap());
static DMG_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)%").unwrap());
static PLUNDER_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:level\s*(\d+)\s*plunder|tier\s*(\d+)\s*(?:trophies|plunder)|chiến\s*lợi\s*phẩm\s*(?:cấp|bậc)\s*(\d+))").unwrap()
});
static POS_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"X:(\d+)\s+Y:(\d+)").unwrap());
static NUMBER_ONLY_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)").unwrap());

pub fn clean_text(text: &str) -> String {
    if !text.contains('<') {
        return text.trim().to_string();
    }
    HTML_TAG_REGEX.replace_all(text, "").trim().to_string()
}

pub fn format_timestamp(raw_time: i64) -> (String, String) {
    if raw_time <= 0 {
        return ("N/A".to_string(), "N/A".to_string());
    }

    let secs = if raw_time > 100_000_000_000 {
        raw_time / 1_000_000
    } else {
        raw_time
    };

    let dt_utc = match DateTime::from_timestamp(secs, 0) {
        Some(dt) => dt,
        None => return (raw_time.to_string(), raw_time.to_string()),
    };

    let dt_vn = dt_utc + Duration::try_hours(7).unwrap_or_else(|| Duration::hours(7));

    (
        dt_utc.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        dt_vn.format("%Y-%m-%d %H:%M:%S").to_string(),
    )
}

pub fn extract_account_info(mail: &LilithValue) -> (String, String) {
    let mut account_id = mail
        .get("receiver")
        .and_then(|v| v.as_str())
        .map(|r| r.strip_prefix("player_").unwrap_or(r).trim().to_string())
        .unwrap_or_default();

    let mut player_name = String::new();
    if let Some(body) = mail.get("body") {
        if let Some(content) = body.get("content") {
            if let Some(self_char) = content.get("SelfChar") {
                if let Some(name) = self_char.get("PName").and_then(|v| v.as_str()) {
                    player_name = name.trim().to_string();
                }
                if account_id.is_empty() {
                    if let Some(pid) = self_char.get("PId").and_then(|v| v.as_i64()) {
                        if pid > 0 {
                            account_id = pid.to_string();
                        }
                    }
                }
            }
        }
    }
    (account_id, player_name)
}

pub fn is_barbarian_battle_report(mail: &LilithValue) -> bool {
    let body = match mail.get("body") {
        Some(b) => b,
        None => return false,
    };
    let content = match body.get("content") {
        Some(c) => c,
        None => return false,
    };
    let attacks = match content.get("Attacks").and_then(|a| a.as_table()) {
        Some(a) => a,
        None => return false,
    };

    for (_atk_id, atk) in attacks {
        if atk.get("NpcKillLoot").is_some() {
            return true;
        }
        if let Some(cidt) = atk.get("CIdt") {
            let pid = cidt.get("PId").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let npcbtype = cidt.get("NpcBType").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
            let is_fort = cidt.get("IsFort").and_then(|v| v.as_bool()).unwrap_or(false);
            if pid < 0.0 && !is_fort && npcbtype == 1 {
                return true;
            }
        }
    }
    false
}

pub fn is_fort_combat_report(mail: &LilithValue) -> bool {
    if mail.get("type").and_then(|v| v.as_str()) != Some("Battle") {
        return false;
    }
    let body = match mail.get("body") {
        Some(b) => b,
        None => return false,
    };
    let content = match body.get("content") {
        Some(c) => c,
        None => return false,
    };
    let attacks = match content.get("Attacks").and_then(|a| a.as_table()) {
        Some(a) => a,
        None => return false,
    };

    for (_atk_id, atk) in attacks {
        if let Some(cidt) = atk.get("CIdt") {
            let is_fort = cidt.get("IsFort").and_then(|v| v.as_bool()).unwrap_or(false);
            let npcbtype = cidt.get("NpcBType").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
            let pid = cidt.get("PId").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if is_fort || npcbtype == 2 || pid < 0.0 {
                return true;
            }
        }
    }
    false
}

pub fn get_commander_name(id: u32) -> String {
    crate::model::get_commander_name(id)
}

pub fn is_pvp_battle_report(mail: &LilithValue) -> bool {
    if mail.get("type").and_then(|v| v.as_str()) != Some("Battle") {
        return false;
    }
    if is_barbarian_battle_report(mail) {
        return false;
    }
    let body = match mail.get("body") {
        Some(b) => b,
        None => return false,
    };
    let content = match body.get("content") {
        Some(c) => c,
        None => return false,
    };
    let attacks = match content.get("Attacks").and_then(|a| a.as_table()) {
        Some(a) => a,
        None => return false,
    };

    for (_atk_id, atk) in attacks {
        if let Some(cidt) = atk.get("CIdt") {
            let pid = cidt.get("PId").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if pid > 0.0 {
                return true;
            }
        }
    }
    false
}

pub fn classify_mail(mail: &LilithValue) -> Option<&'static str> {
    let box_name = mail.get("box").and_then(|v| v.as_str()).unwrap_or("");
    if box_name != "Report" && box_name != "Archive" {
        return None;
    }

    if is_barbarian_battle_report(mail) {
        return Some("barbarian");
    }

    if is_fort_combat_report(mail) {
        return Some("fort_combat");
    }

    if is_pvp_battle_report(mail) {
        return Some("pvp");
    }

    if mail.get("type").and_then(|v| v.as_str()) == Some("Rss") {
        return Some("gathering");
    }

    let body = mail.get("body")?;
    let sub_t = body.get("subType").and_then(|v| v.as_u32()).unwrap_or(0);
    let sub_p = body.get("subParam").and_then(|v| v.as_u32()).unwrap_or(0);

    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .or_else(|| mail.get("title").and_then(|v| v.as_str()))
        .unwrap_or("");
    let sub = body.get("subTitle").and_then(|v| v.as_str()).unwrap_or("");
    let content_raw = body.get("content").and_then(|v| v.as_str()).unwrap_or("");

    let is_canceled = |s: &str| {
        s.contains("canceled") || s.contains("đã bị hủy") || s.contains("Canceled")
    };
    if is_canceled(title) || is_canceled(sub) || is_canceled(content_raw) {
        return None;
    }

    let has_attachments = mail
        .get("attachments")
        .and_then(|a| a.as_table())
        .map(|t| !t.is_empty())
        .unwrap_or(false);

    if sub_t == 11
        && sub_p == 4
        && (has_attachments
            || content_raw.contains("destroyed")
            || content_raw.contains("tiêu diệt")
            || title.contains("destroyed")
            || title.contains("tiêu diệt"))
    {
        return Some("motte");
    }

    if sub_t == 11
        && sub_p == 1
        && (has_attachments
            || content_raw.contains("destroyed")
            || content_raw.contains("phá hủy")
            || title.contains("destroyed")
            || title.contains("phá hủy"))
    {
        return Some("fort");
    }

    let tgt = body
        .get("targetName")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let content = clean_text(content_raw);
    let all_txt = format!("{} {} {} {}", title, sub, content, tgt).to_lowercase();

    if all_txt.contains("canceled") || all_txt.contains("đã bị hủy") {
        return None;
    }

    if all_txt.contains("motte")
        && (has_attachments
            || all_txt.contains("destroyed")
            || all_txt.contains("tiêu diệt"))
    {
        return Some("motte");
    }

    if (all_txt.contains("barbarian fort")
        || (all_txt.contains("pháo đài")
            && (all_txt.contains("dã man") || all_txt.contains("barbarian") || all_txt.contains("barbaria"))))
        && (has_attachments
            || all_txt.contains("destroyed")
            || all_txt.contains("phá hủy"))
    {
        return Some("fort");
    }

    if has_attachments {
        return Some("reward_other");
    }

    None
}

#[allow(dead_code)]
pub fn format_barbarian_target(levels: &[u32]) -> (String, String) {
    crate::model::format_barbarian_target(levels)
}

pub fn format_barbarian_target_with_npc(levels: &[u32], npc_types: &[u32]) -> (String, String) {
    crate::model::format_barbarian_target_with_npc(levels, npc_types)
}

pub fn extract_barbarian_battle_details(
    mail: &LilithValue,
    filename: &str,
    catalog: &LootCatalog,
) -> Result<BattleRecord, String> {
    let body = mail.get("body");
    let content = body.and_then(|b| b.get("content"));
    let attacks = content
        .and_then(|c| c.get("Attacks"))
        .and_then(|a| a.as_table());

    let raw_time = mail
        .get("time")
        .and_then(|v| v.as_i64())
        .or_else(|| content.and_then(|c| c.get("Ets")).and_then(|v| v.as_i64()))
        .unwrap_or(0);
    let (time_utc, time_vn) = format_timestamp(raw_time);

    let mail_id = mail
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            mail.get("id")
                .and_then(|v| v.as_i64())
                .map(|i| i.to_string())
                .unwrap_or_default()
        });

    let mut items = Vec::new();
    let mut item_totals: HashMap<String, i64> = HashMap::new();
    let mut levels: Vec<u32> = Vec::new();
    let mut npc_types: Vec<u32> = Vec::new();
    let mut pos_x: u32 = 0;
    let mut pos_y: u32 = 0;
    let mut severely_wounded_taken: u64 = 0;
    let mut dead_taken: u64 = 0;
    let mut severely_wounded_dealt: u64 = 0;
    let mut dead_dealt: u64 = 0;
    let mut power_lost: u64 = 0;

    let self_char = content.and_then(|c| c.get("SelfChar"));
    let mut primary_commander_id = self_char
        .and_then(|sc| sc.get("HId"))
        .and_then(|v| v.as_u32())
        .unwrap_or(0);
    let mut secondary_commander_id = self_char
        .and_then(|sc| sc.get("HId2"))
        .and_then(|v| v.as_u32())
        .unwrap_or(0);

    // Fallback to STs if SelfChar did not carry HId
    if primary_commander_id == 0 {
        if let Some(sts) = content.and_then(|c| c.get("STs")).and_then(|s| s.as_table()) {
            if let Some((_k, st)) = sts.iter().next() {
                primary_commander_id = st.get("HId").and_then(|v| v.as_u32()).unwrap_or(0);
                secondary_commander_id = st.get("HId2").and_then(|v| v.as_u32()).unwrap_or(0);
            }
        }
    }

    let primary_commander_name = get_commander_name(primary_commander_id);
    let secondary_commander_name = get_commander_name(secondary_commander_id);

    let mut primary_is_expertised = self_char
        .and_then(|sc| sc.get("HAw"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut secondary_is_expertised = self_char
        .and_then(|sc| sc.get("HAw2"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if !primary_is_expertised {
        if let Some(hss) = self_char.and_then(|sc| sc.get("HSS")).and_then(|h| h.as_table()) {
            if hss.len() >= 5 || hss.contains_key("5") {
                primary_is_expertised = true;
            }
        }
    }
    if !secondary_is_expertised {
        if let Some(hss2) = self_char.and_then(|sc| sc.get("HSS2")).and_then(|h| h.as_table()) {
            if hss2.len() >= 5 || hss2.contains_key("5") {
                secondary_is_expertised = true;
            }
        }
    }

    if let Some(att_map) = attacks {
        for (_atk_id, atk) in att_map {
            let cidt = atk.get("CIdt");
            let is_fort = cidt
                .and_then(|c| c.get("IsFort"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let npcbtype = cidt
                .and_then(|c| c.get("NpcBType"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as i64;

            if !is_fort && npcbtype == 1 {
                if let Some(cidt) = cidt {
                    if let Some(hlv) = cidt.get("HLv").and_then(|v| v.as_u32()) {
                        if hlv > 0 && hlv <= 55 {
                            levels.push(hlv);
                        }
                    }
                    if let Some(nt) = cidt.get("NpcType").and_then(|v| v.as_u32()) {
                        if nt > 0 {
                            npc_types.push(nt);
                        }
                    }
                }
            }

            let is_valid_target = !is_fort && (npcbtype == 1 || atk.get("NpcKillLoot").is_some());
            if is_valid_target || (pos_x == 0 && pos_y == 0) {
                if let Some(cidt) = cidt {
                    if let Some(cpos) = cidt.get("CastlePos") {
                        let x = cpos.get("X").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let y = cpos.get("Y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        if x > 0.0 && y > 0.0 {
                            pos_x = (x / 6.0).round() as u32;
                            pos_y = (y / 6.0).round() as u32;
                        }
                    }
                }

                if let Some(pos) = atk.get("Pos") {
                    let x = pos.get("X").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = pos.get("Y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if x > 0.0 && y > 0.0 {
                        pos_x = (x / 6.0).round() as u32;
                        pos_y = (y / 6.0).round() as u32;
                    }
                }
            }

            if let Some(dmg) = atk.get("Damage") {
                dead_taken += dmg.get("Death").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                severely_wounded_taken += dmg.get("BadHurt").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                if let Some(p) = dmg.get("Power").and_then(|v| v.as_f64()) {
                    if p < 0.0 {
                        power_lost += (-p).round() as u64;
                    }
                }
            }

            if let Some(kill) = atk.get("Kill") {
                dead_dealt += kill.get("Death").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                severely_wounded_dealt += kill.get("BadHurt").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
            }

            if let Some(loots_map) = atk.get("NpcKillLoot").and_then(|l| l.as_table()) {
                for (_loot_id, item_val) in loots_map {
                    let itype = item_val.get("Type").and_then(|v| v.as_u32()).unwrap_or(0);
                    let isub = item_val.get("SubType").and_then(|v| v.as_u32()).unwrap_or(0);
                    let val = item_val.get("Value").and_then(|v| v.as_i64()).unwrap_or(0);
                    let pic = item_val
                        .get("PIC")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();

                    let info = catalog.get_item_info(
                        itype,
                        isub,
                        if pic.is_empty() { None } else { Some(&pic) },
                    );

                    *item_totals.entry(info.name_vi.clone()).or_insert(0) += val;

                    items.push(ItemDrop {
                        itype,
                        sub_type: isub,
                        value: val,
                        pic,
                        name_vi: info.name_vi,
                        name_en: info.name_en,
                        category: info.category,
                        sprites: info.sprites,
                    });
                }
            }
        }
    }

    let (motte_level, target) = format_barbarian_target_with_npc(&levels, &npc_types);

    let content_desc = target.clone();
    let (account_id, player_name) = extract_account_info(mail);

    Ok(BattleRecord {
        filename: filename.to_string(),
        mail_id,
        battle_type: "barbarian".to_string(),
        time_raw: raw_time,
        time_utc,
        time_vn,
        target,
        target_level: motte_level,
        talent_add: 0,
        pos_x: pos_x as i32,
        pos_y: pos_y as i32,
        damage_pct: 100,
        plunder_tier: 0,
        items,
        item_totals,
        content: content_desc,
        account_id,
        player_name,
        primary_commander_id,
        primary_commander_name,
        secondary_commander_id,
        secondary_commander_name,
        primary_is_expertised,
        secondary_is_expertised,
        dead_dealt,
        dead_taken,
        severely_wounded_dealt,
        severely_wounded_taken,
        power_lost,
        ..Default::default()
    })
}

pub fn extract_gathering_details(
    mail: &LilithValue,
    filename: &str,
) -> Result<BattleRecord, String> {
    let raw_time = mail
        .get("time")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let (time_utc, time_vn) = format_timestamp(raw_time);

    let mail_id = mail
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            mail.get("id")
                .and_then(|v| v.as_i64())
                .map(|i| i.to_string())
                .unwrap_or_default()
        });

    let body = mail.get("body").ok_or_else(|| "Missing mail body".to_string())?;
    let content = body.get("content").and_then(|c| c.as_table()).ok_or_else(|| "Missing or invalid body content".to_string())?;

    let res_type = content.get("ResType").and_then(|v| v.as_u32()).unwrap_or(0);
    let level = content.get("Level").and_then(|v| v.as_u32()).unwrap_or(0);
    let res_value = content.get("ResValue").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let talent_add = content.get("talentAdd").and_then(|v| v.as_f64()).unwrap_or(0.0);

    let (res_name, res_name_en, category) = match res_type {
        1 => ("Thực phẩm", "Food", "resource"),
        2 => ("Gỗ", "Wood", "resource"),
        3 => ("Đá", "Stone", "resource"),
        4 => ("Vàng", "Gold", "resource"),
        5 => ("Đá quý", "Gems", "gems"),
        _ => ("Tài nguyên khác", "Other Resources", "resource"),
    };

    let target = if (1..=5).contains(&res_type) {
        if level > 0 {
            format!("Mỏ {} Cấp {}", res_name, level)
        } else {
            format!("Mỏ {}", res_name)
        }
    } else if level > 0 {
        format!("Mỏ Thu Thập Cấp {}", level)
    } else {
        "Mỏ Thu Thập".to_string()
    };

    let base_val = res_value.round() as i64;
    let talent_val = talent_add.round() as i64;

    let mut items = Vec::new();
    let mut item_totals = HashMap::new();

    if base_val > 0 {
        let sprites = match res_type {
            1 => vec!["img_food.png".to_string()],
            2 => vec!["img_wood.png".to_string()],
            3 => vec!["img_stone.png".to_string()],
            4 => vec!["img_gold.png".to_string()],
            5 => vec!["img_gem.png".to_string()],
            9 => vec!["img_Crystal.png".to_string()],
            _ => Vec::new(),
        };
        items.push(ItemDrop {
            itype: 1,
            sub_type: res_type,
            value: base_val,
            pic: String::new(),
            name_vi: res_name.to_string(),
            name_en: res_name_en.to_string(),
            category: category.to_string(),
            sprites,
        });
        item_totals.insert(res_name.to_string(), base_val);
    }

    let (account_id, player_name) = extract_account_info(mail);

    Ok(BattleRecord {
        filename: filename.to_string(),
        mail_id,
        battle_type: "gathering".to_string(),
        time_raw: raw_time,
        time_utc,
        time_vn,
        target,
        target_level: if level > 0 { level.to_string() } else { String::new() },
        talent_add: talent_val,
        pos_x: 0,
        pos_y: 0,
        damage_pct: 0,
        plunder_tier: 0,
        items,
        item_totals,
        content: String::new(),
        account_id,
        player_name,
        ..Default::default()
    })
}

pub fn extract_motte_details(
    mail: &LilithValue,
    filename: &str,
    catalog: &LootCatalog,
    pre_classified: Option<&str>,
) -> Result<BattleRecord, String> {
    let btype = match pre_classified {
        Some(bt) => bt,
        None => classify_mail(mail).unwrap_or("other"),
    };

    if btype == "barbarian" || is_barbarian_battle_report(mail) {
        return extract_barbarian_battle_details(mail, filename, catalog);
    }

    if btype == "fort_combat" || is_fort_combat_report(mail) {
        let mut rec = extract_barbarian_battle_details(mail, filename, catalog)?;
        rec.battle_type = "fort_combat".to_string();
        rec.target = "Barbarian Fort Combat".to_string();
        return Ok(rec);
    }

    if btype == "pvp" || is_pvp_battle_report(mail) {
        return extract_pvp_battle_details(mail, filename);
    }

    if btype == "gathering" {
        return extract_gathering_details(mail, filename);
    }

    let body = mail.get("body");
    let content_raw = body
        .and_then(|b| b.get("content"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let content = clean_text(content_raw);
    let mut found_lvl: Option<u32> = None;
    if let Some(caps) = LEVEL_REGEX.captures(&content) {
        if let Some(m) = caps.get(1).or_else(|| caps.get(2)) {
            found_lvl = m.as_str().parse().ok();
        }
    }

    let target_raw = body
        .and_then(|b| b.get("targetName"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if found_lvl.is_none() && !target_raw.is_empty() {
        if let Some(caps) = NUMBER_ONLY_REGEX.captures(target_raw) {
            if let Some(m) = caps.get(1) {
                found_lvl = m.as_str().parse().ok();
            }
        }
    }

    let motte_level_str = match found_lvl {
        Some(lvl) => lvl.to_string(),
        None => target_raw.to_string(),
    };

    let damage_pct = DMG_REGEX
        .captures(&content)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse().ok())
        .unwrap_or(0);

    let plunder_tier = PLUNDER_REGEX
        .captures(&content)
        .and_then(|c| c.get(1).or_else(|| c.get(2)).or_else(|| c.get(3)))
        .and_then(|m| m.as_str().parse().ok())
        .unwrap_or(0);

    let mut pos_x = 0;
    let mut pos_y = 0;
    if let Some(caps) = POS_REGEX.captures(&content) {
        if let (Some(x), Some(y)) = (caps.get(1), caps.get(2)) {
            pos_x = x.as_str().parse().unwrap_or(0);
            pos_y = y.as_str().parse().unwrap_or(0);
        }
    }

    let display_target = match btype {
        "motte" => {
            if !motte_level_str.is_empty() {
                format!("Motte {}", motte_level_str)
            } else {
                "Motte".to_string()
            }
        }
        "fort" => {
            if !motte_level_str.is_empty() {
                format!("Pháo Đài Cấp {}", motte_level_str)
            } else {
                "Pháo Đài Dã Man".to_string()
            }
        }
        "barbarian" => {
            if !motte_level_str.is_empty() {
                if let Ok(lvl) = motte_level_str.parse::<u32>() {
                    crate::model::get_npc_name_by_level(lvl)
                        .unwrap_or_else(|| format!("Lvl {} Barbarians", lvl))
                } else {
                    format!("Lvl {} Barbarians", motte_level_str)
                }
            } else {
                body.and_then(|b| b.get("title"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Barbarians")
                    .to_string()
            }
        }
        _ => body
            .and_then(|b| b.get("title"))
            .and_then(|v| v.as_str())
            .or_else(|| mail.get("title").and_then(|v| v.as_str()))
            .unwrap_or("Phần thưởng")
            .to_string(),
    };

    let raw_time = mail.get("time").and_then(|v| v.as_i64()).unwrap_or(0);
    let (time_utc, time_vn) = format_timestamp(raw_time);

    let mail_id = mail
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            mail.get("id")
                .and_then(|v| v.as_i64())
                .map(|i| i.to_string())
                .unwrap_or_default()
        });

    let mut items = Vec::new();
    let mut item_totals: HashMap<String, i64> = HashMap::new();

    if let Some(att_map) = mail.get("attachments").and_then(|a| a.as_table()) {
        for (_att_id, att_val) in att_map {
            if let Some(loots_map) = att_val.get("loot").and_then(|l| l.as_table()) {
                for (_loot_id, item_val) in loots_map {
                    let itype = item_val.get("Type").and_then(|v| v.as_u32()).unwrap_or(0);
                    let isub = item_val.get("SubType").and_then(|v| v.as_u32()).unwrap_or(0);
                    let val = item_val.get("Value").and_then(|v| v.as_i64()).unwrap_or(0);
                    let pic = item_val
                        .get("PIC")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();

                    let info = catalog.get_item_info(itype, isub, Some(&pic));

                    *item_totals.entry(info.name_vi.clone()).or_insert(0) += val;

                    items.push(ItemDrop {
                        itype,
                        sub_type: isub,
                        value: val,
                        pic,
                        name_vi: info.name_vi,
                        name_en: info.name_en,
                        category: info.category,
                        sprites: info.sprites,
                    });
                }
            }
        }
    }

    let (account_id, player_name) = extract_account_info(mail);

    let mut primary_commander_id: u32 = 0;
    let mut secondary_commander_id: u32 = 0;
    let mut primary_is_expertised = false;
    let mut secondary_is_expertised = false;
    let mut dead_dealt: u64 = 0;
    let mut dead_taken: u64 = 0;
    let mut severely_wounded_dealt: u64 = 0;
    let mut severely_wounded_taken: u64 = 0;
    let mut power_lost: u64 = 0;

    if let Some(content_table) = body.and_then(|b| b.get("content")).and_then(|c| c.as_table()) {
        let self_char = content_table.get("SelfChar");
        primary_commander_id = self_char
            .and_then(|sc| sc.get("HId"))
            .and_then(|v| v.as_u32())
            .unwrap_or(0);
        secondary_commander_id = self_char
            .and_then(|sc| sc.get("HId2"))
            .and_then(|v| v.as_u32())
            .unwrap_or(0);

        if primary_commander_id == 0 {
            if let Some(sts) = content_table.get("STs").and_then(|s| s.as_table()) {
                if let Some((_k, st)) = sts.iter().next() {
                    primary_commander_id = st.get("HId").and_then(|v| v.as_u32()).unwrap_or(0);
                    secondary_commander_id = st.get("HId2").and_then(|v| v.as_u32()).unwrap_or(0);
                }
            }
        }

        primary_is_expertised = self_char
            .and_then(|sc| sc.get("HAw"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        secondary_is_expertised = self_char
            .and_then(|sc| sc.get("HAw2"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if !primary_is_expertised {
            if let Some(hss) = self_char.and_then(|sc| sc.get("HSS")).and_then(|h| h.as_table()) {
                if hss.len() >= 5 || hss.contains_key("5") {
                    primary_is_expertised = true;
                }
            }
        }
        if !secondary_is_expertised {
            if let Some(hss2) = self_char.and_then(|sc| sc.get("HSS2")).and_then(|h| h.as_table()) {
                if hss2.len() >= 5 || hss2.contains_key("5") {
                    secondary_is_expertised = true;
                }
            }
        }

        if let Some(attacks) = content_table.get("Attacks").and_then(|a| a.as_table()) {
            for (_atk_id, atk) in attacks {
                if let Some(dmg) = atk.get("Damage") {
                    dead_taken += dmg.get("Death").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                    severely_wounded_taken += dmg.get("BadHurt").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                    if let Some(p) = dmg.get("Power").and_then(|v| v.as_f64()) {
                        if p < 0.0 {
                            power_lost += (-p).round() as u64;
                        }
                    }
                }
                if let Some(kill) = atk.get("Kill") {
                    dead_dealt += kill.get("Death").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                    severely_wounded_dealt += kill.get("BadHurt").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                }
            }
        }
    }

    let primary_commander_name = get_commander_name(primary_commander_id);
    let secondary_commander_name = get_commander_name(secondary_commander_id);

    Ok(BattleRecord {
        filename: filename.to_string(),
        mail_id,
        battle_type: btype.to_string(),
        time_raw: raw_time,
        time_utc,
        time_vn,
        target: display_target,
        target_level: motte_level_str,
        talent_add: 0,
        pos_x,
        pos_y,
        damage_pct,
        plunder_tier,
        items,
        item_totals,
        content,
        account_id,
        player_name,
        primary_commander_id,
        primary_commander_name,
        secondary_commander_id,
        secondary_commander_name,
        primary_is_expertised,
        secondary_is_expertised,
        dead_dealt,
        dead_taken,
        severely_wounded_dealt,
        severely_wounded_taken,
        power_lost,
        ..Default::default()
    })
}
