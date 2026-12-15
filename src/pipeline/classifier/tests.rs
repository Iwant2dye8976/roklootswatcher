use super::*;

    use indexmap::IndexMap;

    #[test]
    fn test_clean_text() {
        assert_eq!(clean_text("Hello World"), "Hello World");
        assert_eq!(clean_text("<color=#FF0000>Thắng lợi</color>"), "Thắng lợi");
        assert_eq!(clean_text("   <b>X: 500 Y: 600</b>   "), "X: 500 Y: 600");
    }

    #[test]
    fn test_classify_motte_fast_path() {
        let mut body = IndexMap::new();
        body.insert("subType".to_string(), LilithValue::U8(11));
        body.insert("subParam".to_string(), LilithValue::U8(4));
        body.insert("title".to_string(), LilithValue::String("Tiêu diệt Motte".to_string()));

        let mut mail_map = IndexMap::new();
        mail_map.insert("box".to_string(), LilithValue::String("Report".to_string()));
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mut att = IndexMap::new();
        att.insert("item1".to_string(), LilithValue::Null);
        mail_map.insert("attachments".to_string(), LilithValue::Table(att));

        let mail = LilithValue::Table(mail_map);
        assert_eq!(classify_mail(&mail), Some("motte"));
    }

    #[test]
    fn test_classify_fort_fast_path() {
        let mut body = IndexMap::new();
        body.insert("subType".to_string(), LilithValue::U8(11));
        body.insert("subParam".to_string(), LilithValue::U8(1));
        body.insert("title".to_string(), LilithValue::String("Phá hủy Pháo Đài".to_string()));

        let mut mail_map = IndexMap::new();
        mail_map.insert("box".to_string(), LilithValue::String("Report".to_string()));
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mut att = IndexMap::new();
        att.insert("item1".to_string(), LilithValue::Null);
        mail_map.insert("attachments".to_string(), LilithValue::Table(att));

        let mail = LilithValue::Table(mail_map);
        assert_eq!(classify_mail(&mail), Some("fort"));
    }

    #[test]
    fn test_classify_reject_non_report_box() {
        let mut body = IndexMap::new();
        body.insert("subType".to_string(), LilithValue::U8(11));
        body.insert("subParam".to_string(), LilithValue::U8(4));
        body.insert("title".to_string(), LilithValue::String("Tiêu diệt Motte".to_string()));

        let mut mail_map = IndexMap::new();
        mail_map.insert("box".to_string(), LilithValue::String("System".to_string()));
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mut att = IndexMap::new();
        att.insert("item1".to_string(), LilithValue::Null);
        mail_map.insert("attachments".to_string(), LilithValue::Table(att));

        let mail = LilithValue::Table(mail_map);
        assert_eq!(classify_mail(&mail), None);
    }

    #[test]
    fn test_classify_canceled_rally() {
        let mut body = IndexMap::new();
        body.insert("subType".to_string(), LilithValue::U8(11));
        body.insert("subParam".to_string(), LilithValue::U8(4));
        body.insert("title".to_string(), LilithValue::String("Tập kích đã bị hủy".to_string()));

        let mut mail_map = IndexMap::new();
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mail = LilithValue::Table(mail_map);
        assert_eq!(classify_mail(&mail), None);
    }

    #[test]
    fn test_classify_and_extract_persistent_mail_95837234179264017425() {
        use crate::lilith_stream::decode_mail_file;
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.95837234179264017425");
        let mail = decode_mail_file(&path).expect("Target barbarian mail should decode");

        let btype = classify_mail(&mail);
        assert_eq!(btype, Some("barbarian"), "Persistent.Mail.95837234179264017425 must be classified as barbarian");

        let catalog = LootCatalog::load_from_candidates(None);
        let rec = extract_motte_details(&mail, "Persistent.Mail.95837234179264017425", &catalog, btype).expect("Should extract details");

        assert_eq!(rec.battle_type, "barbarian");
        assert_eq!(rec.target, "Lvl 50 English Soldiers");
        assert_eq!(rec.target_level, "50");
        assert_eq!(rec.pos_x, 781);
        assert_eq!(rec.pos_y, 525);
        assert_eq!(rec.damage_pct, 100);
        assert_eq!(rec.plunder_tier, 0);
        assert_eq!(rec.items.len(), 4, "Must extract 4 loot items");
        assert!(rec.item_totals.contains_key("Pha Lê"), "Should contain Pha Lê");
        assert_eq!(rec.item_totals.get("Pha Lê"), Some(&688));
        assert!(rec.item_totals.contains_key("Sách Kiến Thức Cấp 3"), "Should contain Sách EXP");
        assert_eq!(rec.item_totals.get("Sách Kiến Thức Cấp 3"), Some(&10));

        // PvE Severely wounded / healing & commander verification
        assert_eq!(rec.primary_commander_id, 37);
        assert_eq!(rec.primary_commander_name, "Lohar");
        assert_eq!(rec.secondary_commander_id, 575);
        assert_eq!(rec.secondary_commander_name, "Achilles");
        assert_eq!(rec.severely_wounded_taken, 19);
        assert_eq!(rec.power_lost, 190);
        let (t4, t5) = rec.troop_tier_breakdown();
        // 190 power for 19 wounded => 10 power/unit => 100% T5
        assert_eq!(t4, 0);
        assert_eq!(t5, 19);
    }

    #[test]
    fn test_pass_first_occupation_not_classified_as_barbarian() {
        use crate::lilith_stream::decode_mail_file;
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.57774831178214367624");
        if let Ok(mail) = decode_mail_file(&path) {
            let btype = classify_mail(&mail);
            assert_ne!(btype, Some("barbarian"), "Pass First Occupation must NOT be classified as barbarian");
            assert_eq!(btype, Some("reward_other"));
        }
    }

    #[test]
    fn test_chained_barbarian_battle_extraction() {
        use crate::lilith_stream::decode_mail_file;
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.79355196177398328125");
        if let Ok(mail) = decode_mail_file(&path) {
            let box_name = mail.get("box").and_then(|v| v.as_str());
            let mail_type = mail.get("type").and_then(|v| v.as_str());
            println!("BOX: {:?}, TYPE: {:?}", box_name, mail_type);
            let is_bb = is_barbarian_battle_report(&mail);
            println!("is_barbarian_battle_report: {}", is_bb);
            let btype = classify_mail(&mail);
            assert_eq!(btype, Some("barbarian"));

            let catalog = LootCatalog::load_from_candidates(None);
            let rec = extract_motte_details(&mail, "Persistent.Mail.79355196177398328125", &catalog, btype).expect("Should extract chained details");
            assert_eq!(rec.target, "Lvl 47-52 English Soldiers (x27)");
            assert_eq!(rec.target_level, "47-52");
            assert!(!rec.items.is_empty());

            // PvE Severely wounded / healing & commander verification
            assert_eq!(rec.primary_commander_id, 595);
            assert_eq!(rec.primary_commander_name, "Sun Tzu (P)");
            assert_eq!(rec.secondary_commander_id, 196);
            assert_eq!(rec.secondary_commander_name, "Choe Yeong");
            assert_eq!(rec.severely_wounded_taken, 1794);
            assert_eq!(rec.power_lost, 17940);
            let (t4, t5) = rec.troop_tier_breakdown();
            // 17940 power for 1794 wounded => 10 power/unit => 100% T5
            assert_eq!(t4, 0);
            assert_eq!(t5, 1794);
        }
    }

    #[test]
    fn test_mixed_barbarian_and_fort_extraction() {
        use crate::lilith_stream::decode_mail_file;
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.95953682179264410425");
        if let Ok(mail) = decode_mail_file(&path) {
            let btype = classify_mail(&mail);
            assert_eq!(btype, Some("barbarian"));

            let catalog = LootCatalog::load_from_candidates(None);
            let rec = extract_motte_details(&mail, "Persistent.Mail.95953682179264410425", &catalog, btype)
                .expect("Should extract mixed fort barbarian battle");
            assert_eq!(rec.target, "Lvl 52 English Soldiers");
            assert_eq!(rec.target_level, "52");
            assert_eq!(rec.pos_x, 772);
            assert_eq!(rec.pos_y, 531);
            assert_eq!(rec.item_totals.get("Pha Lê"), Some(&688));
            assert_eq!(rec.item_totals.get("Sách Kiến Thức Cấp 3"), Some(&10));
        }
    }

    #[test]
    fn test_extract_motte_details_delegates_to_gathering() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let mail = crate::lilith_stream::decode_mail_file(&path).expect("Decode mail");
        let catalog = LootCatalog::load_from_candidates(None);
        let rec = extract_motte_details(&mail, "Persistent.Mail.1002220217856803764", &catalog, None)
            .expect("Should extract gathering via extract_motte_details");
        assert_eq!(rec.battle_type, "gathering");
        assert_eq!(rec.target, "Mỏ Đá Cấp 6");
    }

    #[test]
    fn test_classify_and_extract_gathering_mail() {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("tests/fixtures/Persistent.Mail.1002220217856803764");
        let mail = crate::lilith_stream::decode_mail_file(&path).expect("Must decode sample RSS mail");
        assert_eq!(classify_mail(&mail), Some("gathering"));

        let rec = extract_gathering_details(&mail, "Persistent.Mail.1002220217856803764")
            .expect("Must extract gathering details");
        assert_eq!(rec.battle_type, "gathering");
        assert_eq!(rec.target, "Mỏ Đá Cấp 6");
        assert_eq!(rec.target_level, "6");
        assert_eq!(rec.pos_x, 0);
        assert_eq!(rec.pos_y, 0);
        assert_eq!(rec.talent_add, 4071);
        assert_eq!(rec.items.len(), 1);
        assert_eq!(rec.items[0].itype, 1);
        assert_eq!(rec.items[0].sub_type, 3);
        assert_eq!(rec.items[0].name_vi, "Đá");
        assert_eq!(rec.items[0].name_en, "Stone");
        assert_eq!(rec.items[0].value, 23462);
        assert_eq!(rec.item_totals.get("Đá"), Some(&23462));
    }

    #[test]
    fn test_extract_gathering_unknown_res_type_fallback() {
        use indexmap::IndexMap;
        let mut content = IndexMap::new();
        content.insert("ResType".to_string(), LilithValue::U8(99));
        content.insert("Level".to_string(), LilithValue::U8(4));
        content.insert("ResValue".to_string(), LilithValue::Number(50000.0));
        content.insert("talentAdd".to_string(), LilithValue::Number(500.0));

        let mut body = IndexMap::new();
        body.insert("content".to_string(), LilithValue::Table(content));

        let mut mail_map = IndexMap::new();
        mail_map.insert("box".to_string(), LilithValue::String("Report".to_string()));
        mail_map.insert("type".to_string(), LilithValue::String("Rss".to_string()));
        mail_map.insert("time".to_string(), LilithValue::Number(1700000000.0));
        mail_map.insert("id".to_string(), LilithValue::String("999".to_string()));
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mail = LilithValue::Table(mail_map);
        let rec = extract_gathering_details(&mail, "mock.mail").expect("Should extract with fallback");
        assert_eq!(rec.target, "Mỏ Thu Thập Cấp 4");
        assert_eq!(rec.talent_add, 500);
        assert_eq!(rec.items[0].name_vi, "Tài nguyên khác");
        assert_eq!(rec.items[0].name_en, "Other Resources");
        assert_eq!(rec.items[0].value, 50000);
    }

    #[test]
    fn test_extract_account_info() {
        use indexmap::IndexMap;
        let mut self_char = IndexMap::new();
        self_char.insert("PName".to_string(), LilithValue::String("GovernorOne".to_string()));
        self_char.insert("PId".to_string(), LilithValue::Number(12345678.0));

        let mut content = IndexMap::new();
        content.insert("SelfChar".to_string(), LilithValue::Table(self_char));

        let mut body = IndexMap::new();
        body.insert("content".to_string(), LilithValue::Table(content));

        let mut mail_map = IndexMap::new();
        mail_map.insert("receiver".to_string(), LilithValue::String("player_12345678".to_string()));
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mail = LilithValue::Table(mail_map);
        let (acc_id, p_name) = extract_account_info(&mail);
        assert_eq!(acc_id, "12345678");
        assert_eq!(p_name, "GovernorOne");
    }

    #[test]
    fn test_classify_and_extract_pvp_battle_report() {
        use indexmap::IndexMap;
        let mut self_char = IndexMap::new();
        self_char.insert("PName".to_string(), LilithValue::String("GovernorOne".to_string()));
        self_char.insert("PId".to_string(), LilithValue::Number(139825469.0));
        self_char.insert("HId".to_string(), LilithValue::Number(198.0));
        self_char.insert("HId2".to_string(), LilithValue::Number(140.0));

        let mut cidt = IndexMap::new();
        cidt.insert("PId".to_string(), LilithValue::Number(5752412.0));
        cidt.insert("PName".to_string(), LilithValue::String("EnemyGov".to_string()));
        cidt.insert("HId".to_string(), LilithValue::Number(179.0));
        cidt.insert("HId2".to_string(), LilithValue::Number(6.0));

        let mut dmg = IndexMap::new();
        dmg.insert("KillScore".to_string(), LilithValue::Number(250_000.0));
        dmg.insert("Death".to_string(), LilithValue::Number(500.0));
        dmg.insert("BadHurt".to_string(), LilithValue::Number(12000.0));

        let mut kill = IndexMap::new();
        kill.insert("KillScore".to_string(), LilithValue::Number(100_000.0));
        kill.insert("Death".to_string(), LilithValue::Number(100.0));
        kill.insert("BadHurt".to_string(), LilithValue::Number(4900.0));

        let mut pos = IndexMap::new();
        pos.insert("X".to_string(), LilithValue::Number(3600.0));
        pos.insert("Y".to_string(), LilithValue::Number(3000.0));

        let mut atk = IndexMap::new();
        atk.insert("CIdt".to_string(), LilithValue::Table(cidt));
        atk.insert("Damage".to_string(), LilithValue::Table(dmg));
        atk.insert("Kill".to_string(), LilithValue::Table(kill));
        atk.insert("Pos".to_string(), LilithValue::Table(pos));

        let mut attacks = IndexMap::new();
        attacks.insert("1".to_string(), LilithValue::Table(atk));

        let mut content = IndexMap::new();
        content.insert("SelfChar".to_string(), LilithValue::Table(self_char));
        content.insert("Attacks".to_string(), LilithValue::Table(attacks));

        let mut body = IndexMap::new();
        body.insert("content".to_string(), LilithValue::Table(content));

        let mut mail_map = IndexMap::new();
        mail_map.insert("box".to_string(), LilithValue::String("Report".to_string()));
        mail_map.insert("type".to_string(), LilithValue::String("Battle".to_string()));
        mail_map.insert("id".to_string(), LilithValue::String("pvp_1001".to_string()));
        mail_map.insert("time".to_string(), LilithValue::Number(1700000000000000.0));
        mail_map.insert("body".to_string(), LilithValue::Table(body));

        let mail = LilithValue::Table(mail_map);
        assert_eq!(classify_mail(&mail), Some("pvp"));

        let catalog = LootCatalog::empty();
        let rec = extract_motte_details(&mail, "Persistent.Mail.pvp_1001", &catalog, None)
            .expect("Must extract PvP battle record");

        assert_eq!(rec.battle_type, "pvp");
        assert_eq!(rec.pvp_combat_type, "open-field");
        assert_eq!(rec.primary_commander_id, 198);
        assert_eq!(rec.primary_commander_name, "Ragnar Lodbrok (P)");
        assert_eq!(rec.secondary_commander_id, 140);
        assert_eq!(rec.secondary_commander_name, "Scipio Africanus (P)");
        assert_eq!(rec.target_primary_commander_id, 179);
        assert_eq!(rec.target_primary_commander_name, "Zhuge Liang");
        assert_eq!(rec.target_secondary_commander_id, 6);
        assert_eq!(rec.target_secondary_commander_name, "Yi Seong-Gye");
        assert_eq!(rec.kp_gained, 250_000.0);
        assert_eq!(rec.kp_lost, 100_000.0);
        assert_eq!(rec.dead_dealt, 100);
        assert_eq!(rec.dead_taken, 500);
        assert_eq!(rec.severely_wounded_dealt, 4900);
        assert_eq!(rec.severely_wounded_taken, 12000);
        assert_eq!(rec.pos_x, 600);
        assert_eq!(rec.pos_y, 500);
        assert_eq!(rec.target, "[Zhuge Liang/Yi Seong-Gye]-EnemyGov");
        assert_eq!(rec.target_player_name, "EnemyGov");
    }

    #[test]
    fn test_classify_and_extract_pvp_rally_and_garrison() {
        use indexmap::IndexMap;

        // 1. Self Rally report via IsRally: true inside SelfChar
        let mut self_char_rally = IndexMap::new();
        self_char_rally.insert("PName".to_string(), LilithValue::String("RallyLeader".to_string()));
        self_char_rally.insert("IsRally".to_string(), LilithValue::Bool(true));
        self_char_rally.insert("HId".to_string(), LilithValue::Number(186.0));

        let mut content_rally = IndexMap::new();
        content_rally.insert("SelfChar".to_string(), LilithValue::Table(self_char_rally));
        content_rally.insert("Attacks".to_string(), LilithValue::Table(IndexMap::new()));

        let mut body_rally = IndexMap::new();
        body_rally.insert("content".to_string(), LilithValue::Table(content_rally));

        let mut mail_rally = IndexMap::new();
        mail_rally.insert("type".to_string(), LilithValue::String("Battle".to_string()));
        mail_rally.insert("id".to_string(), LilithValue::String("rally_01".to_string()));
        mail_rally.insert("body".to_string(), LilithValue::Table(body_rally));

        let rec_rally = extract_pvp_battle_details(&LilithValue::Table(mail_rally), "Persistent.Mail.rally_01")
            .expect("Must parse rally report");
        assert_eq!(rec_rally.pvp_combat_type, "rally");

        // 2. Garrison report via IsRally outside SelfChar
        let mut self_char_def = IndexMap::new();
        self_char_def.insert("PName".to_string(), LilithValue::String("Defender".to_string()));
        self_char_def.insert("HId".to_string(), LilithValue::Number(3.0));

        let mut enemy_cidt = IndexMap::new();
        enemy_cidt.insert("PName".to_string(), LilithValue::String("EnemyRallyLeader".to_string()));
        enemy_cidt.insert("PId".to_string(), LilithValue::Number(99999.0));

        let mut atk_def = IndexMap::new();
        atk_def.insert("CIdt".to_string(), LilithValue::Table(enemy_cidt));

        let mut attacks_def = IndexMap::new();
        attacks_def.insert("1".to_string(), LilithValue::Table(atk_def));

        let mut content_def = IndexMap::new();
        content_def.insert("SelfChar".to_string(), LilithValue::Table(self_char_def));
        content_def.insert("IsRally".to_string(), LilithValue::Bool(true));
        content_def.insert("Attacks".to_string(), LilithValue::Table(attacks_def));

        let mut body_def = IndexMap::new();
        body_def.insert("content".to_string(), LilithValue::Table(content_def));

        let mut mail_def = IndexMap::new();
        mail_def.insert("type".to_string(), LilithValue::String("Battle".to_string()));
        mail_def.insert("id".to_string(), LilithValue::String("def_01".to_string()));
        mail_def.insert("body".to_string(), LilithValue::Table(body_def));

        let rec_def = extract_pvp_battle_details(&LilithValue::Table(mail_def), "Persistent.Mail.def_01")
            .expect("Must parse garrison defense report");
        assert_eq!(rec_def.pvp_combat_type, "garrison");

        // 3. Open-field report: no IsRally anywhere
        let mut self_char_field = IndexMap::new();
        self_char_field.insert("PName".to_string(), LilithValue::String("FieldPlayer".to_string()));
        self_char_field.insert("HId".to_string(), LilithValue::Number(1.0));

        let mut enemy_field = IndexMap::new();
        enemy_field.insert("PName".to_string(), LilithValue::String("EnemyField".to_string()));
        enemy_field.insert("PId".to_string(), LilithValue::Number(88888.0));

        let mut atk_field = IndexMap::new();
        atk_field.insert("CIdt".to_string(), LilithValue::Table(enemy_field));

        let mut attacks_field = IndexMap::new();
        attacks_field.insert("1".to_string(), LilithValue::Table(atk_field));

        let mut content_field = IndexMap::new();
        content_field.insert("SelfChar".to_string(), LilithValue::Table(self_char_field));
        content_field.insert("Attacks".to_string(), LilithValue::Table(attacks_field.clone()));

        let mut body_field = IndexMap::new();
        body_field.insert("content".to_string(), LilithValue::Table(content_field));

        let mut mail_field = IndexMap::new();
        mail_field.insert("type".to_string(), LilithValue::String("Battle".to_string()));
        mail_field.insert("id".to_string(), LilithValue::String("field_01".to_string()));
        mail_field.insert("body".to_string(), LilithValue::Table(body_field));

        let rec_field = extract_pvp_battle_details(&LilithValue::Table(mail_field), "Persistent.Mail.field_01")
            .expect("Must parse field report");
        assert_eq!(rec_field.pvp_combat_type, "open-field");

        // 4. Structure garrison defense report via SelfChar ShId/CT
        let mut self_char_struct = IndexMap::new();
        self_char_struct.insert("PName".to_string(), LilithValue::String("Defender".to_string()));
        self_char_struct.insert("HId".to_string(), LilithValue::Number(3.0));
        self_char_struct.insert("ShId".to_string(), LilithValue::Number(112.0));
        self_char_struct.insert("CT".to_string(), LilithValue::Number(4.0));

        let mut content_struct = IndexMap::new();
        content_struct.insert("SelfChar".to_string(), LilithValue::Table(self_char_struct));
        content_struct.insert("Attacks".to_string(), LilithValue::Table(attacks_field));

        let mut body_struct = IndexMap::new();
        body_struct.insert("content".to_string(), LilithValue::Table(content_struct));

        let mut mail_struct = IndexMap::new();
        mail_struct.insert("type".to_string(), LilithValue::String("Battle".to_string()));
        mail_struct.insert("id".to_string(), LilithValue::String("struct_01".to_string()));
        mail_struct.insert("body".to_string(), LilithValue::Table(body_struct));

        let rec_struct = extract_pvp_battle_details(&LilithValue::Table(mail_struct), "Persistent.Mail.struct_01")
            .expect("Must parse structure garrison report");
        assert_eq!(rec_struct.pvp_combat_type, "garrison");
    }

    #[test]
    fn test_classify_field_battles_persistent_mail_29039955179474478925() {
        use crate::lilith_stream::parse_stream;
        use std::path::Path;

        let mail_files = [
            ("mail_vault/Persistent.Mail.29039955179474478925", false),
            ("mail_vault/Persistent.Mail.29041473179474483025", true),
            ("mail_vault/Persistent.Mail.29042171179474485025", true),
        ];

        for (file_path, expected_death) in mail_files {
            let path = Path::new(file_path);
            if !path.exists() {
                continue;
            }
            let data = std::fs::read(path).expect("Failed to read mail file");
            let mut pos = 9;
            let root = parse_stream(&data, &mut pos).expect("Failed to parse mail stream");
            let rec = extract_pvp_battle_details(&root, file_path).expect("Must parse pvp details");
            assert_eq!(rec.battle_type, "pvp");
            assert_eq!(rec.pvp_combat_type, "open-field", "File {} must be open-field", file_path);
            assert!(!rec.pvp_troop_key.is_empty(), "File {} must have pvp_troop_key", file_path);
            assert_eq!(rec.is_death, expected_death, "File {} death flag mismatch", file_path);
        }
    }

    #[test]
    fn test_commanders_yaml_lookup() {
        assert_eq!(get_commander_name(0), "");
        assert_eq!(get_commander_name(1), "Julius Caesar");
        assert_eq!(get_commander_name(3), "Sun Tzu");
        assert_eq!(get_commander_name(37), "Lohar");
        assert_eq!(get_commander_name(99), "Æthelflæd");
        assert_eq!(get_commander_name(140), "Scipio Africanus (P)");
        assert_eq!(get_commander_name(148), "Joan of Arc (P)");
        assert_eq!(get_commander_name(185), "Liu Che");
        assert_eq!(get_commander_name(186), "Ashurbanipal");
        assert_eq!(get_commander_name(198), "Ragnar Lodbrok (P)");
        assert_eq!(get_commander_name(506), "Shapur I");
        assert_eq!(get_commander_name(509), "Qin Shi Huang");
        assert_eq!(get_commander_name(540), "Arthur Pendragon");
        assert_eq!(get_commander_name(545), "Bai Qi");
        assert_eq!(get_commander_name(575), "Achilles");
        assert_eq!(get_commander_name(595), "Sun Tzu (P)");
        assert_eq!(get_commander_name(618), "Pelagius (P)");
    }

    #[test]
    fn test_fort_combat_report_classification_and_extraction() {
        let test_path = std::path::Path::new("testmails/Persistent.Mail.52946193179535015225");
        if !test_path.exists() {
            return;
        }
        let mail = crate::lilith_stream::decode_mail_file(test_path).expect("Decode fort combat mail");
        assert_eq!(classify_mail(&mail), Some("fort_combat"));

        let catalog = LootCatalog::load_from_candidates(None);
        let rec = extract_motte_details(&mail, "Persistent.Mail.52946193179535015225", &catalog, Some("fort_combat"))
            .expect("Extract fort combat record");

        assert_eq!(rec.battle_type, "fort_combat");
        assert_eq!(rec.severely_wounded_taken, 2516);
        assert_eq!(rec.power_lost, 22610);
        let (t4, t5) = rec.troop_tier_breakdown();
        // 4 * 425 + 10 * 2091 = 1700 + 20910 = 22610
        assert_eq!(t4, 425);
        assert_eq!(t5, 2091);
        assert_eq!(rec.primary_commander_id, 545);
        assert_eq!(rec.secondary_commander_id, 185);
    }

