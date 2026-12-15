use std::collections::HashMap;
use std::path::PathBuf;

use super::*;
use super::config::secret_store;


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

