use std::collections::HashMap;

use crate::lilith_stream::LilithValue;
use crate::model::BattleRecord;
use super::{extract_account_info, format_timestamp, get_commander_name};

fn lilith_bool_or_truthy(val: Option<&LilithValue>) -> bool {
    match val {
        Some(LilithValue::Bool(b)) => *b,
        Some(LilithValue::Number(n)) => *n > 0.0,
        Some(LilithValue::String(s)) => s.eq_ignore_ascii_case("true") || s == "1",
        _ => false,
    }
}

pub fn extract_pvp_battle_details(
    mail: &LilithValue,
    filename: &str,
) -> Result<BattleRecord, String> {
    let body = mail.get("body").ok_or_else(|| "Missing mail body".to_string())?;
    let content = body.get("content").ok_or_else(|| "Missing body content".to_string())?;

    let raw_time = mail
        .get("time")
        .and_then(|v| v.as_i64())
        .or_else(|| content.get("Ets").and_then(|v| v.as_i64()))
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

    let self_char = content.get("SelfChar");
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
        if let Some(sts) = content.get("STs").and_then(|s| s.as_table()) {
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

    // let sc = content.get("SelfChar");

    let mut is_garrison = lilith_bool_or_truthy(content.get("IsRally"));
    if !is_garrison {
        if let Some(sc) = content.get("SelfChar") {
            let shid = sc.get("ShId").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let ct = sc.get("CT").and_then(|v| v.as_f64()).unwrap_or(1.0);
            if shid > 0.0 || (ct > 1.0 && (ct == 4.0 || ct == 5.0)) {
                is_garrison = true;
            }
        }
    }

    let mut kp_gained = 0.0;
    let mut kp_lost = 0.0;
    let mut dead_dealt: u64 = 0;
    let mut dead_taken: u64 = 0;
    let mut severely_wounded_dealt: u64 = 0;
    let mut severely_wounded_taken: u64 = 0;
    let mut power_lost: u64 = 0;
    let mut pos_x: i32 = 0;
    let mut pos_y: i32 = 0;
    let mut enemy_names: Vec<String> = Vec::new();
    let mut target_primary_commander_id: u32 = 0;
    let mut target_secondary_commander_id: u32 = 0;
    let mut target_primary_is_expertised = false;
    let mut target_secondary_is_expertised = false;

    if let Some(attacks) = content.get("Attacks").and_then(|a| a.as_table()) {
        for (_atk_id, atk) in attacks {
            let cidt = atk.get("CIdt");
            let pid = cidt
                .and_then(|c| c.get("PId"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            if pid <= 0.0 {
                continue;
            }

            if let Some(cidt) = cidt {
                if let Some(ename) = cidt.get("PName").and_then(|v| v.as_str()) {
                    let trimmed = ename.trim();
                    if !trimmed.is_empty() && !enemy_names.iter().any(|n| n == trimmed) {
                        enemy_names.push(trimmed.to_string());
                    }
                }
                if target_primary_commander_id == 0 {
                    target_primary_commander_id = cidt.get("HId").and_then(|v| v.as_u32()).unwrap_or(0);
                    target_secondary_commander_id = cidt.get("HId2").and_then(|v| v.as_u32()).unwrap_or(0);
                    target_primary_is_expertised = cidt.get("HAw").and_then(|v| v.as_bool()).unwrap_or(false);
                    target_secondary_is_expertised = cidt.get("HAw2").and_then(|v| v.as_bool()).unwrap_or(false);
                    if !target_primary_is_expertised {
                        if let Some(hss) = cidt.get("HSS").and_then(|h| h.as_table()) {
                            if hss.len() >= 5 || hss.contains_key("5") {
                                target_primary_is_expertised = true;
                            }
                        }
                    }
                    if !target_secondary_is_expertised {
                        if let Some(hss2) = cidt.get("HSS2").and_then(|h| h.as_table()) {
                            if hss2.len() >= 5 || hss2.contains_key("5") {
                                target_secondary_is_expertised = true;
                            }
                        }
                    }
                }
            }

            if let Some(dmg) = atk.get("Damage") {
                kp_gained += dmg.get("KillScore").and_then(|v| v.as_f64()).unwrap_or(0.0);
                dead_taken += dmg.get("Death").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                severely_wounded_taken += dmg.get("BadHurt").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                if let Some(p) = dmg.get("Power").and_then(|v| v.as_f64()) {
                    if p < 0.0 {
                        power_lost += (-p).round() as u64;
                    }
                }
            }

            if let Some(kill) = atk.get("Kill") {
                kp_lost += kill.get("KillScore").and_then(|v| v.as_f64()).unwrap_or(0.0);
                dead_dealt += kill.get("Death").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
                severely_wounded_dealt += kill.get("BadHurt").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u64;
            }

            if pos_x == 0 && pos_y == 0 {
                if let Some(pos) = atk.get("Pos") {
                    let x = pos.get("X").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let y = pos.get("Y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if x > 0.0 && y > 0.0 {
                        pos_x = (x / 6.0).round() as i32;
                        pos_y = (y / 6.0).round() as i32;
                    }
                }
            }
        }
    }

    let is_self_rally = lilith_bool_or_truthy(content.get("SelfChar").and_then(|sc| sc.get("IsRally")));
    let pvp_combat_type = if is_self_rally {
    "rally".to_string()
    } else if is_garrison {
        "garrison".to_string()
    } else {
        "open-field".to_string()
    };

    let (account_id, player_name) = extract_account_info(mail);
    let target_primary_commander_name = get_commander_name(target_primary_commander_id);
    let target_secondary_commander_name = get_commander_name(target_secondary_commander_id);

    let target_pair_display = if !target_secondary_commander_name.is_empty() {
        format!("{}/{}", target_primary_commander_name, target_secondary_commander_name)
    } else if !target_primary_commander_name.is_empty() {
        target_primary_commander_name.clone()
    } else {
        String::new()
    };

    let target_player_name = if !enemy_names.is_empty() {
        if enemy_names.len() == 1 {
            enemy_names[0].clone()
        } else {
            format!("{} +{}", enemy_names[0], enemy_names.len() - 1)
        }
    } else {
        String::new()
    };

    let target = if !target_pair_display.is_empty() && !target_player_name.is_empty() {
        format!("[{}]-{}", target_pair_display, target_player_name)
    } else if !target_pair_display.is_empty() {
        format!("[{}]", target_pair_display)
    } else if !target_player_name.is_empty() {
        format!("vs {}", target_player_name)
    } else {
        "PvP".to_string()
    };

    let ctk = self_char
        .and_then(|sc| sc.get("CTK"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let sov_cnt = content
        .get("SOv")
        .and_then(|sov| sov.get("Cnt"))
        .and_then(|v| v.as_f64());

    let samples_cnt = content
        .get("Samples")
        .and_then(|s| s.as_table())
        .and_then(|t| t.values().last())
        .and_then(|last| last.get("Cnt"))
        .and_then(|v| v.as_f64());

    let is_death = sov_cnt == Some(0.0) || samples_cnt == Some(0.0);

    let pvp_troop_key = if !ctk.is_empty() {
        ctk
    } else {
        format!("pvp_{}_{}", mail_id, raw_time)
    };

    Ok(BattleRecord {
        filename: filename.to_string(),
        mail_id,
        battle_type: "pvp".to_string(),
        time_raw: raw_time,
        time_utc,
        time_vn,
        target: target.clone(),
        target_level: pvp_combat_type.clone(),
        talent_add: 0,
        pos_x,
        pos_y,
        damage_pct: 100,
        plunder_tier: 0,
        items: Vec::new(),
        item_totals: HashMap::new(),
        content: target,
        account_id,
        player_name,
        pvp_combat_type,
        primary_commander_id,
        primary_commander_name,
        secondary_commander_id,
        secondary_commander_name,
        target_primary_commander_id,
        target_primary_commander_name,
        target_secondary_commander_id,
        target_secondary_commander_name,
        primary_is_expertised,
        secondary_is_expertised,
        target_primary_is_expertised,
        target_secondary_is_expertised,
        target_player_name,
        kp_gained,
        kp_lost,
        dead_dealt,
        dead_taken,
        severely_wounded_dealt,
        severely_wounded_taken,
        power_lost,
        pvp_troop_key,
        is_death,
        ..Default::default()
    })
}
