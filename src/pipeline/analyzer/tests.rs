use super::*;


    #[test]
    fn test_parse_date_str() {
        assert_eq!(
            parse_date_str("2026-10-21 14:30:00"),
            Some(NaiveDate::from_ymd_opt(2026, 10, 21).unwrap())
        );
        assert_eq!(
            parse_date_str("2026-05-01"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("2026/10/22"),
            Some(NaiveDate::from_ymd_opt(2026, 10, 22).unwrap())
        );
        assert_eq!(
            parse_date_str("22/10/2026"),
            Some(NaiveDate::from_ymd_opt(2026, 10, 22).unwrap())
        );
        assert_eq!(
            parse_date_str("22-10-2026"),
            Some(NaiveDate::from_ymd_opt(2026, 10, 22).unwrap())
        );
        assert_eq!(
            parse_date_str("22.10.2026"),
            Some(NaiveDate::from_ymd_opt(2026, 10, 22).unwrap())
        );
        assert_eq!(
            parse_date_str("2026-5-1"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("1/5/2026"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("1-5-2026"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("2026.5.1"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("1.5.2026"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("2026-5-1 14:30:00"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(
            parse_date_str("Ngày 1/5/2026"),
            Some(NaiveDate::from_ymd_opt(2026, 5, 1).unwrap())
        );
        assert_eq!(parse_date_str(""), None);
        assert_eq!(parse_date_str("invalid-date"), None);
    }

    #[test]
    fn test_parse_date_str_with_multibyte_utf8() {
        let s = "123456789ư";
        assert_eq!(parse_date_str(s), None);

        assert_eq!(parse_date_str("Ngày 22/10/2026"), Some(NaiveDate::from_ymd_opt(2026, 10, 22).unwrap()));
    }

    #[test]
    fn test_filter_records_by_date() {
        let make_rec = |time_vn: &str, time_raw: i64| BattleRecord {
            filename: "".into(),
            mail_id: "".into(),
            battle_type: "barbarian".into(),
            time_raw,
            time_utc: "".into(),
            time_vn: time_vn.into(),
            target: "".into(),
            target_level: "".into(),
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

        let recs = vec![
            make_rec("2026-10-18 10:00:00", 0),
            make_rec("2026-10-20 12:00:00", 0),
            make_rec("2026-10-22 08:00:00", 0),
        ];

        let d18 = NaiveDate::from_ymd_opt(2026, 10, 18).unwrap();
        let d20 = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();
        let d22 = NaiveDate::from_ymd_opt(2026, 10, 22).unwrap();

        let f20 = filter_records_by_date(&recs, Some(d20), Some(d20), None);
        assert_eq!(f20.len(), 1);
        assert_eq!(f20[0].time_vn, "2026-10-20 12:00:00");

        let f18_20 = filter_records_by_date(&recs, Some(d18), Some(d20), None);
        assert_eq!(f18_20.len(), 2);

        let f_swap = filter_records_by_date(&recs, Some(d22), Some(d20), None);
        assert_eq!(f_swap.len(), 2);

        let f_iter = filter_records_by_date(
            recs.iter().filter(|r| r.time_vn.starts_with("2026-10-20")),
            Some(d18),
            Some(d22),
            None,
        );
        assert_eq!(f_iter.len(), 1);
        assert_eq!(f_iter[0].time_vn, "2026-10-20 12:00:00");
    }

    #[test]
    fn test_get_latest_records_excludes_old_records() {
        let make_rec = |mail_id: &str, time_vn: &str, time_raw: i64| BattleRecord {
            filename: "".into(),
            mail_id: mail_id.into(),
            battle_type: "motte".into(),
            time_raw,
            time_utc: "".into(),
            time_vn: time_vn.into(),
            target: format!("Target {}", mail_id),
            target_level: "".into(),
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

        let recs = vec![
            make_rec("old_2022", "2022-08-21 07:03:04", 1661040184654146),
            make_rec("old_2025", "2025-01-30 02:24:20", 1738178660507109),
            make_rec("new_1", "2026-10-23 09:00:00", 1792720000000000),
            make_rec("new_2", "2026-10-23 10:00:00", 1792723600000000),
            make_rec("new_3", "2026-10-23 10:30:00", 1792725400000000),
            make_rec("new_4", "2026-10-23 11:00:00", 1792727200000000),
            make_rec("new_5", "2026-10-23 11:30:00", 1792729000000000),
        ];

        let latest = get_latest_records(&recs, 5);
        assert_eq!(latest.len(), 5);

        assert_eq!(latest[0].mail_id, "new_5");
        assert_eq!(latest[1].mail_id, "new_4");
        assert_eq!(latest[2].mail_id, "new_3");
        assert_eq!(latest[3].mail_id, "new_2");
        assert_eq!(latest[4].mail_id, "new_1");

        assert!(latest.iter().all(|r| r.mail_id != "old_2022" && r.mail_id != "old_2025"));
    }

    #[test]
    fn test_chained_barbarian_item_aggregation_no_drop_rate_inflation() {
        let mut items = Vec::new();
        for _ in 0..4 {
            items.push(ItemDrop {
                itype: 1,
                sub_type: 5,
                value: 10,
                pic: "".into(),
                name_vi: "Gems".into(),
                name_en: "Gems".into(),
                category: "Gems".into(),
                sprites: vec![],
            });
        }

        let record = BattleRecord {
            filename: "chained.mail".into(),
            mail_id: "123".into(),
            battle_type: "barbarian".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: "2026-10-24 10:00:00".into(),
            target: "Dã Man Cấp 25".into(),
            target_level: "25".into(),
            talent_add: 0,
            pos_x: 100,
            pos_y: 200,
            damage_pct: 100,
            plunder_tier: 0,
            items,
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let stats = generate_statistics(&[record]);
        let gem_stat = stats.item_stats.get("1_5").expect("Must have Gems stats");

        assert_eq!(gem_stat.battle_count, 1, "Battle count must be 1 per battle even if chained kills drop same item");
        assert_eq!(gem_stat.total_quantity, 40);
        assert_eq!(gem_stat.max_in_battle, 40);
        assert_eq!(gem_stat.min_in_battle, 40);
    }

    #[test]
    fn test_filter_records_by_rolling_days() {
        let today = current_date_vn();
        let yest = today - Duration::days(1);
        let make_rec = |d: NaiveDate| BattleRecord {
            filename: "".into(),
            mail_id: "".into(),
            battle_type: "barbarian".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: format!("{} 12:00:00", d),
            target: "".into(),
            target_level: "".into(),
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

        let rec_today = make_rec(today);
        let rec_yest = make_rec(yest);
        let recs = vec![rec_today.clone(), rec_yest.clone()];

        let filtered_today = filter_records_by_date(&recs, None, None, Some(1));
        assert_eq!(filtered_today.len(), 1);
        assert_eq!(filtered_today[0].time_vn, rec_today.time_vn);

        let filtered_2days = filter_records_by_date(&recs, None, None, Some(2));
        assert_eq!(filtered_2days.len(), 2);
    }

    #[test]
    fn test_item_stat_by_battle_type_distribution() {
        let rec_motte = BattleRecord {
            filename: "motte.mail".into(),
            mail_id: "m1".into(),
            battle_type: "motte".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: "2026-10-24 10:00:00".into(),
            target: "Motte 10".into(),
            target_level: "10".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 1,
            items: vec![ItemDrop {
                itype: 1,
                sub_type: 9,
                value: 9000,
                pic: "".into(),
                name_vi: "Pha Lê".into(),
                name_en: "Crystals".into(),
                category: "Pha Lê".into(),
                sprites: vec![],
            }],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let rec_barb = BattleRecord {
            filename: "barb.mail".into(),
            mail_id: "b1".into(),
            battle_type: "barbarian".into(),
            time_raw: 1001,
            time_utc: "".into(),
            time_vn: "2026-10-24 10:05:00".into(),
            target: "Dã Man Cấp 25".into(),
            target_level: "25".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![ItemDrop {
                itype: 1,
                sub_type: 9,
                value: 11000,
                pic: "".into(),
                name_vi: "Pha Lê".into(),
                name_en: "Crystals".into(),
                category: "Pha Lê".into(),
                sprites: vec![],
            }],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let stats = generate_statistics(&[rec_motte, rec_barb]);
        let crystal_stat = stats.item_stats.get("1_9").expect("Crystal stat must exist");
        assert_eq!(crystal_stat.total_quantity, 20000);
        assert_eq!(crystal_stat.by_battle_type.get("motte"), Some(&9000));
        assert_eq!(crystal_stat.by_battle_type.get("barbarian"), Some(&11000));
    }

    #[test]
    fn test_plunder_tier_aggregation_and_battle_items_reuse() {
        let make_item = |itype: u32, sub_type: u32, value: i64| ItemDrop {
            itype,
            sub_type,
            value,
            pic: "".into(),
            name_vi: format!("Item {}_{}", itype, sub_type),
            name_en: format!("Item {}_{}", itype, sub_type),
            category: "Other".into(),
            sprites: vec![],
        };

        let rec1 = BattleRecord {
            filename: "rec1.mail".into(),
            mail_id: "r1".into(),
            battle_type: "barbarian".into(),
            time_raw: 1000,
            time_utc: "".into(),
            time_vn: "2026-10-24 10:00:00".into(),
            target: "Fort".into(),
            target_level: "5".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 20,
            plunder_tier: 1,
            items: vec![
                make_item(1, 9, 100),
                make_item(2, 7005, 4),
                make_item(2, 130, 10),
                make_item(2, 92, 5),
                make_item(2, 58, 15),
                make_item(2, 9998, 2),
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let rec2 = BattleRecord {
            filename: "rec2.mail".into(),
            mail_id: "r2".into(),
            battle_type: "barbarian".into(),
            time_raw: 1001,
            time_utc: "".into(),
            time_vn: "2026-10-24 10:05:00".into(),
            target: "Fort".into(),
            target_level: "5".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 40,
            plunder_tier: 1,
            items: vec![
                make_item(1, 9, 200),
                make_item(2, 7005, 6),
                make_item(2, 130, 20),
                make_item(2, 92, 15),
                make_item(2, 58, 25),
                make_item(2, 9998, 3),
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let rec3 = BattleRecord {
            filename: "rec3.mail".into(),
            mail_id: "r3".into(),
            battle_type: "barbarian".into(),
            time_raw: 1002,
            time_utc: "".into(),
            time_vn: "2026-10-24 10:10:00".into(),
            target: "Fort".into(),
            target_level: "6".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 60,
            plunder_tier: 2,
            items: vec![
                make_item(1, 9, 500),
                make_item(2, 7005, 10),
                make_item(2, 130, 50),
                make_item(2, 92, 30),
                make_item(2, 58, 40),
                make_item(2, 9998, 10),
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let stats = generate_statistics(&[rec1, rec2, rec3]);

        assert_eq!(stats.total_battles, 3);
        assert_eq!(stats.min_damage_pct, 20);
        assert_eq!(stats.max_damage_pct, 60);
        assert_eq!(stats.avg_damage_pct, 40.0);

        let t1 = stats.plunder_breakdown.get(&1).expect("Tier 1 must exist");
        assert_eq!(t1.tier, 1);
        assert_eq!(t1.count, 2);
        assert_eq!(t1.min_dmg, 20);
        assert_eq!(t1.max_dmg, 40);
        assert_eq!(t1.avg_dmg, 30.0);
        assert_eq!(t1.avg_crystal, 150);
        assert_eq!(t1.avg_res_packs, 5);
        assert_eq!(t1.avg_tomes, 15);
        assert_eq!(t1.avg_heal_spd, 50);
        assert_eq!(t1.avg_univ_spd, 100);
        assert_eq!(t1.starlight, 5);

        let t2 = stats.plunder_breakdown.get(&2).expect("Tier 2 must exist");
        assert_eq!(t2.tier, 2);
        assert_eq!(t2.count, 1);
        assert_eq!(t2.min_dmg, 60);
        assert_eq!(t2.max_dmg, 60);
        assert_eq!(t2.avg_dmg, 60.0);
        assert_eq!(t2.avg_crystal, 500);
        assert_eq!(t2.avg_res_packs, 10);
        assert_eq!(t2.avg_tomes, 50);
        assert_eq!(t2.avg_heal_spd, 150);
        assert_eq!(t2.avg_univ_spd, 200);
        assert_eq!(t2.starlight, 10);

        let crystal_stat = stats.item_stats.get("1_9").expect("Crystals stat must exist");
        assert_eq!(crystal_stat.battle_count, 3);
        assert_eq!(crystal_stat.total_quantity, 800);
        assert_eq!(crystal_stat.min_in_battle, 100);
        assert_eq!(crystal_stat.max_in_battle, 500);
    }

    #[test]
    fn test_calculate_ap_cost_tiers() {
        assert_eq!(calculate_ap_cost("fort", "5"), 150);
        assert_eq!(calculate_ap_cost("fort", "10"), 150);
        assert_eq!(calculate_ap_cost("fort", "11"), 300);
        assert_eq!(calculate_ap_cost("fort", "15"), 300);
        assert_eq!(calculate_ap_cost("motte", "5"), 150);
        assert_eq!(calculate_ap_cost("motte", "12"), 300);
        assert_eq!(calculate_ap_cost("barbarian", "25"), 40);
        assert_eq!(calculate_ap_cost("barbarian", "40"), 40);
        assert_eq!(calculate_ap_cost("barbarian", "41"), 80);
        assert_eq!(calculate_ap_cost("barbarian", "47-52"), 80);
        assert_eq!(calculate_ap_cost("gathering", "5"), 0);
    }

    #[test]
    fn test_ap_economics_zero_ap_safety() {
        let stats = compute_ap_economics(&[], &[]);
        assert_eq!(stats.total_ap_consumed, 0);
        assert_eq!(stats.speedup_mins_per_1k_ap, 0.0);
        assert_eq!(stats.gems_per_1k_ap, 0.0);
        assert_eq!(stats.daily_timeline.len(), 28);
        assert_eq!(stats.target_benchmarks.len(), 0);
    }

    #[test]
    fn test_ap_economics_full_aggregation() {
        use crate::model::ItemDrop;

        let mk_item = |itype: u32, sub_type: u32, value: i64| ItemDrop {
            itype,
            sub_type,
            value,
            pic: "".into(),
            name_vi: "".into(),
            name_en: "".into(),
            category: "".into(),
            sprites: vec![],
        };

        let make_battle = |btype: &str, lvl: &str, spd_5m: i64, ap_50: i64, covenant: i64, gems_10: i64, wounded: u64, power_lost: u64| {
            let mut items = Vec::new();
            if spd_5m > 0 {
                items.push(mk_item(2, 58, spd_5m));
            }
            if ap_50 > 0 {
                items.push(mk_item(2, 182, ap_50));
            }
            if covenant > 0 {
                items.push(mk_item(2, 109, covenant));
            }
            if gems_10 > 0 {
                items.push(mk_item(2, 26, gems_10));
            }
            BattleRecord {
                filename: "mail1".into(),
                mail_id: "1".into(),
                battle_type: btype.into(),
                time_raw: 1792720000,
                time_utc: "".into(),
                time_vn: "2026-10-28 10:00:00".into(),
                target: format!("{} Lvl {}", btype, lvl),
                target_level: lvl.into(),
                talent_add: 0,
                pos_x: 0,
                pos_y: 0,
                damage_pct: 100,
                plunder_tier: 0,
                items,
                item_totals: HashMap::new(),
                content: "".into(),
                severely_wounded_taken: wounded,
                power_lost,
            ..Default::default()
            }
        };

        let r1 = make_battle("fort", "5", 10, 1, 1, 3, 100, 1000); // 100 T5 wounded (1000 power)
        let r2 = make_battle("fort", "5", 10, 1, 0, 2, 50, 200);   // 50 T4 wounded (200 power)

        let r3 = make_battle("barbarian", "25", 2, 0, 0, 1, 0, 0);

        let records = vec![r1, r2, r3];
        let econ = compute_ap_economics(&records, &records);

        assert_eq!(econ.total_ap_consumed, 340);
        assert_eq!(econ.total_ap_recovered, 100);
        assert_eq!(econ.net_ap_spent, 240);
        assert!((econ.rebate_pct - 29.41).abs() < 0.1);

        assert!((econ.speedup_mins_per_1k_ap - 323.5).abs() < 0.2);

        assert!((econ.gems_per_1k_ap - 176.47).abs() < 0.2);

        assert_eq!(econ.target_benchmarks.len(), 2);
        let fort_bm = econ.target_benchmarks.iter().find(|b| b.target_name == "Fort Lvl 5").unwrap();
        assert_eq!(fort_bm.battle_count, 2);
        assert_eq!(fort_bm.unit_ap_cost, 150);
        assert_eq!(fort_bm.avg_speedup_mins, 50.0);
        assert_eq!(fort_bm.total_speedup_mins, 100);
        assert_eq!(fort_bm.covenant_drop_rate, 50.0);
        assert_eq!(fort_bm.battle_type, "fort");
        assert_eq!(fort_bm.level, 5);
        assert_eq!(fort_bm.severely_wounded_total, 150);
        assert_eq!(fort_bm.avg_severely_wounded, 75.0);
        assert_eq!(fort_bm.severely_wounded_t4, 50);
        assert_eq!(fort_bm.severely_wounded_t5, 100);

        // Test fort loot correlation with separate fort_combat record
        let fort_loot = make_battle("fort", "6", 10, 0, 1, 0, 0, 0); // severely_wounded_taken = 0
        let mut fort_combat = make_battle("fort_combat", "", 0, 0, 0, 0, 200, 2000); // 200 T5 wounded
        fort_combat.time_raw = fort_loot.time_raw + 500; // 500 micros apart
        fort_combat.mail_id = "fc_test_mail".into();

        let econ_correlated = compute_ap_economics(&[fort_loot], &[fort_combat]);
        let fort6_bm = econ_correlated.target_benchmarks.iter().find(|b| b.target_name == "Fort Lvl 6").unwrap();
        assert_eq!(fort6_bm.severely_wounded_total, 200);
        assert_eq!(fort6_bm.avg_severely_wounded, 200.0);
        assert_eq!(fort6_bm.severely_wounded_t5, 200);
    }

    #[test]
    fn test_ap_economics_ignores_gathering_gems() {
        use crate::model::ItemDrop;

        let gathering_record = BattleRecord {
            filename: "mail_gather".into(),
            mail_id: "gather_1".into(),
            battle_type: "gathering".into(),
            time_raw: 1792720000,
            time_utc: "".into(),
            time_vn: "2026-10-28 10:00:00".into(),
            target: "Mỏ Đá Quý Cấp 2".into(),
            target_level: "2".into(),
            talent_add: 0,
            pos_x: 0,
            pos_y: 0,
            damage_pct: 100,
            plunder_tier: 0,
            items: vec![
                ItemDrop {
                    itype: 1,
                    sub_type: 5,
                    value: 10,
                    pic: "".into(),
                    name_vi: "".into(),
                    name_en: "".into(),
                    category: "".into(),
                    sprites: vec![],
                },
            ],
            item_totals: HashMap::new(),
            content: "".into(),
            ..Default::default()
        };

        let econ = compute_ap_economics(&[gathering_record], &[]);
        assert_eq!(econ.total_ap_consumed, 0);
        assert_eq!(econ.gems_per_1k_ap, 0.0, "Gathering gems must not count in AP economics");
        assert_eq!(econ.target_benchmarks.len(), 0);
    }

    #[test]
    fn test_ap_economics_strictly_ignores_pvp_and_reward_other() {
        use crate::model::ItemDrop;

        let pvp_record = BattleRecord {
            filename: "pvp_mail".into(),
            mail_id: "pvp_1".into(),
            battle_type: "pvp".into(),
            time_raw: 1792720000,
            time_utc: "".into(),
            time_vn: "2026-10-28 10:00:00".into(),
            items: vec![
                ItemDrop {
                    itype: 2,
                    sub_type: 36, // 60 min speedup
                    value: 10,
                    pic: "".into(),
                    name_vi: "Tăng tốc 60 phút".into(),
                    name_en: "60m Speedup".into(),
                    category: "Đa Năng".into(),
                    sprites: vec![],
                },
            ],
            ..Default::default()
        };

        let reward_record = BattleRecord {
            filename: "reward_mail".into(),
            mail_id: "reward_1".into(),
            battle_type: "reward_other".into(),
            time_raw: 1792720000,
            time_utc: "".into(),
            time_vn: "2026-10-28 10:00:00".into(),
            items: vec![
                ItemDrop {
                    itype: 2,
                    sub_type: 36,
                    value: 50, // 3000 min speedup
                    pic: "".into(),
                    name_vi: "Tăng tốc 60 phút".into(),
                    name_en: "60m Speedup".into(),
                    category: "Đa Năng".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 30, // 500 gems
                    value: 10,
                    pic: "".into(),
                    name_vi: "500 Đá quý".into(),
                    name_en: "500 Gems".into(),
                    category: "Đá Quý".into(),
                    sprites: vec![],
                },
            ],
            ..Default::default()
        };

        let econ = compute_ap_economics(&[pvp_record.clone(), reward_record.clone()], &[pvp_record, reward_record]);
        assert_eq!(econ.total_ap_consumed, 0);
        assert_eq!(econ.speedup_mins_per_1k_ap, 0.0);
        assert_eq!(econ.gems_per_1k_ap, 0.0);
        assert_eq!(econ.target_benchmarks.len(), 0);
        for day in &econ.daily_timeline {
            assert_eq!(day.speedup_hours, 0.0);
            assert_eq!(day.ap_consumed, 0);
        }
    }

    #[test]
    fn test_ap_economics_chained_barbarians_ap_and_yield() {
        use crate::model::ItemDrop;

        // 27 chained barbarian kills of level 52 English Soldiers (in-game chaining mechanic: 1 march AP cost = 80 AP)
        let chained_record = BattleRecord {
            filename: "chained_mail".into(),
            mail_id: "chained_1".into(),
            battle_type: "barbarian".into(),
            target: "Lvl 52 English Soldiers (x27)".into(),
            target_level: "52".into(),
            time_raw: 1792720000,
            time_utc: "".into(),
            time_vn: "2026-10-28 10:00:00".into(),
            items: vec![
                ItemDrop {
                    itype: 2,
                    sub_type: 58, // 5 min speedup
                    value: 108,   // 540 minutes total speedup (~20 mins per kill)
                    pic: "".into(),
                    name_vi: "Tăng tốc 5 phút".into(),
                    name_en: "5m Speedup".into(),
                    category: "Đa Năng".into(),
                    sprites: vec![],
                },
                ItemDrop {
                    itype: 2,
                    sub_type: 26, // 10 gems
                    value: 27,    // 270 gems total
                    pic: "".into(),
                    name_vi: "10 Đá quý".into(),
                    name_en: "10 Gems".into(),
                    category: "Đá Quý".into(),
                    sprites: vec![],
                },
            ],
            ..Default::default()
        };

        let econ = compute_ap_economics(&[chained_record.clone()], &[chained_record]);

        // Chaining consumes only initial march AP (80 AP for level 52)
        assert_eq!(econ.total_ap_consumed, 80);
        // 540 min speedup / (80 / 1000) = 6750 min per 1k AP.
        assert!((econ.speedup_mins_per_1k_ap - 6750.0).abs() < 0.01);
        // 270 gems / (80 / 1000) = 3375 gems per 1k AP.
        assert!((econ.gems_per_1k_ap - 3375.0).abs() < 0.01);

        assert_eq!(econ.target_benchmarks.len(), 1);
        let bm = &econ.target_benchmarks[0];
        assert_eq!(bm.battle_count, 1);
        assert_eq!(bm.unit_ap_cost, 80);
        assert!((bm.avg_speedup_mins - 540.0).abs() < 0.01);
        assert!((bm.avg_gems - 270.0).abs() < 0.01);
        assert!((bm.speedup_mins_per_1k_ap - 6750.0).abs() < 0.01);
        assert_eq!(bm.tier_badge, "TIER S+");
    }

    #[test]
    fn test_parse_target_level_ignores_trailing_run_count() {
        // When target_level is empty, (x50) must not be mistaken for level 50
        assert_eq!(parse_target_level_from_str("", "Lvl 25 Barbarians (x50)"), 25);
        assert_eq!(parse_target_level_from_str("", "Lvl 52 English Soldiers (x27)"), 52);
        assert_eq!(parse_target_level_from_str("47-50", "Lvl 47-50 English Soldiers (x3)"), 50);
    }

    #[test]
    fn test_ap_economics_timeline_today_label() {
        let econ = compute_ap_economics(&[], &[]);
        assert_eq!(econ.daily_timeline.len(), 28);
        assert_eq!(econ.daily_timeline[27].date_label, "Today");
        for i in 0..27 {
            assert_ne!(econ.daily_timeline[i].date_label, "Today");
            assert!(econ.daily_timeline[i].date_label.contains('/'));
        }
    }

    #[test]
    fn test_individual_level_target_benchmarks() {
        let m10 = BattleRecord {
            battle_type: "motte".into(),
            target_level: "10".into(),
            ..Default::default()
        };
        let m15 = BattleRecord {
            battle_type: "motte".into(),
            target_level: "15".into(),
            ..Default::default()
        };
        let f9 = BattleRecord {
            battle_type: "fort".into(),
            target_level: "9".into(),
            ..Default::default()
        };
        let b50 = BattleRecord {
            battle_type: "barbarian".into(),
            target_level: "50".into(),
            ..Default::default()
        };

        let records = vec![m10, m15, f9, b50];
        let econ = compute_ap_economics(&records, &records);

        assert_eq!(econ.target_benchmarks.len(), 4);
        assert!(econ.target_benchmarks.iter().any(|b| b.target_name == "Motte Lvl 10" && b.level == 10 && b.unit_ap_cost == 150));
        assert!(econ.target_benchmarks.iter().any(|b| b.target_name == "Motte Lvl 15" && b.level == 15 && b.unit_ap_cost == 300));
        assert!(econ.target_benchmarks.iter().any(|b| b.target_name == "Fort Lvl 9" && b.level == 9 && b.unit_ap_cost == 150));
        assert!(econ.target_benchmarks.iter().any(|b| b.target_name == "Lvl 50 English Soldiers" && b.level == 50 && b.unit_ap_cost == 80));
    }

    #[test]
    fn test_calculate_record_ap_cost_fallback_to_target() {
        let r1 = BattleRecord {
            battle_type: "motte".into(),
            target: "Motte Lvl 15".into(),
            target_level: "".into(),
            ..Default::default()
        };
        assert_eq!(calculate_record_ap_cost(&r1), 300);

        let r2 = BattleRecord {
            battle_type: "fort".into(),
            target: "Pháo đài man rợ cấp 12".into(),
            target_level: "".into(),
            ..Default::default()
        };
        assert_eq!(calculate_record_ap_cost(&r2), 300);

        let econ = compute_ap_economics(&[r1.clone()], &[r1]);
        assert_eq!(econ.total_ap_consumed, 300);
        assert_eq!(econ.target_benchmarks[0].unit_ap_cost, 300);
        assert_eq!(econ.target_benchmarks[0].level, 15);
    }

    #[test]
    fn test_aggregate_troop_combat_stats() {
        let r1 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 198,
            primary_commander_name: "Liu Che".into(),
            secondary_commander_id: 140,
            secondary_commander_name: "Joan Prime".into(),
            kp_gained: 200_000.0,
            kp_lost: 100_000.0,
            dead_dealt: 500,
            dead_taken: 100,
            ..Default::default()
        };
        let r2 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 198,
            primary_commander_name: "Liu Che".into(),
            secondary_commander_id: 140,
            secondary_commander_name: "Joan Prime".into(),
            kp_gained: 100_000.0,
            kp_lost: 50_000.0,
            dead_dealt: 200,
            dead_taken: 50,
            ..Default::default()
        };
        let r3 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 595,
            primary_commander_name: "Achilles".into(),
            secondary_commander_id: 545,
            secondary_commander_name: "Arthur".into(),
            kp_gained: 500_000.0,
            kp_lost: 400_000.0,
            dead_dealt: 2000,
            dead_taken: 1600,
            ..Default::default()
        };
        let r_barb = BattleRecord {
            battle_type: "barbarian".into(),
            kp_gained: 999_999.0,
            ..Default::default()
        };

        let stats = aggregate_troop_combat_stats(&[r1, r2, r3, r_barb]);
        assert_eq!(stats.len(), 2);

        // First should be 595 / 545 -> Sun Tzu (P) / Bai Qi (2000 kills dealt)
        assert_eq!(stats[0].display_pair_name(), "Sun Tzu (P) / Bai Qi");
        assert_eq!(stats[0].kills_dealt(), 2000);
        assert_eq!(stats[0].kills_taken(), 1600);
        assert_eq!(stats[0].kp_gained, 500_000.0);
        assert_eq!(stats[0].kp_lost, 400_000.0);
        assert_eq!(stats[0].trade_ratio_pct(), 125.0);
        assert_eq!(stats[0].battle_count, 1);

        // Second should be 198 / 140 -> Ragnar Lodbrok (P) / Scipio Africanus (P) (700 kills dealt across 2 battles)
        assert_eq!(stats[1].display_pair_name(), "Ragnar Lodbrok (P) / Scipio Africanus (P)");
        assert_eq!(stats[1].kills_dealt(), 700);
        assert_eq!(stats[1].kills_taken(), 150);
        assert_eq!(stats[1].kp_gained, 300_000.0);
        assert_eq!(stats[1].kp_lost, 150_000.0);
        assert_eq!(stats[1].trade_ratio_pct(), 466.7);
        assert_eq!(stats[1].dead_dealt, 700);
        assert_eq!(stats[1].dead_taken, 150);
        assert_eq!(stats[1].battle_count, 2);
    }

    #[test]
    fn test_aggregate_troop_sessions_separates_by_ctk_and_death() {
        // Session 1: Scipio / Liu Che (140 / 185) dispatched at 1794744345
        let s1_b1 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 140,
            secondary_commander_id: 185,
            pvp_troop_key: "122980539_1794744345_140_185".into(),
            time_raw: 1794744345_000_000,
            time_vn: "2026-11-15 19:10:00".into(),
            dead_dealt: 1000,
            dead_taken: 200,
            kp_gained: 10_000.0,
            kp_lost: 2_000.0,
            is_death: false,
            ..Default::default()
        };
        let s1_b2 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 140,
            secondary_commander_id: 185,
            pvp_troop_key: "122980539_1794744345_140_185".into(),
            time_raw: 1794744360_000_000,
            time_vn: "2026-11-15 19:10:15".into(),
            dead_dealt: 500,
            dead_taken: 800,
            kp_gained: 5_000.0,
            kp_lost: 8_000.0,
            is_death: true, // Troop died here!
            ..Default::default()
        };

        // Session 2: Same commander pair dispatched later at 1794744667 (new outing)
        let s2_b1 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 140,
            secondary_commander_id: 185,
            pvp_troop_key: "122980539_1794744667_140_185".into(),
            time_raw: 1794744667_000_000,
            time_vn: "2026-11-15 19:14:00".into(),
            dead_dealt: 3000,
            dead_taken: 500,
            kp_gained: 30_000.0,
            kp_lost: 5_000.0,
            is_death: false,
            ..Default::default()
        };

        // Garrison defense with unique key
        let garrison = BattleRecord {
            battle_type: "pvp".into(),
            pvp_combat_type: "garrison".into(),
            primary_commander_id: 506,
            pvp_troop_key: "garrison_123".into(),
            time_raw: 1794744500_000_000,
            time_vn: "2026-11-15 19:12:00".into(),
            dead_dealt: 5000,
            dead_taken: 1000,
            kp_gained: 50_000.0,
            kp_lost: 10_000.0,
            is_death: false,
            ..Default::default()
        };

        let sessions = aggregate_troop_sessions(&[s1_b1, s1_b2, s2_b1, garrison]);

        // Must be 3 distinct sessions, NOT merged!
        assert_eq!(sessions.len(), 3);

        // Sorted by last_time_raw descending: Session 2 is newest (19:14:00)
        assert_eq!(sessions[0].session_key, "122980539_1794744667_140_185");
        assert_eq!(sessions[0].battle_count, 1);
        assert_eq!(sessions[0].kills_dealt(), 3000);
        assert_eq!(sessions[0].is_death, false);

        // Second is Garrison (19:12:00)
        assert_eq!(sessions[1].session_key, "garrison_123");
        assert_eq!(sessions[1].battle_count, 1);

        // Third is Session 1 (19:10:15) which aggregated 2 battles and ended with death!
        assert_eq!(sessions[2].session_key, "122980539_1794744345_140_185");
        assert_eq!(sessions[2].battle_count, 2);
        assert_eq!(sessions[2].kills_dealt(), 1500); // 1000 + 500
        assert_eq!(sessions[2].kills_taken(), 1000); // 200 + 800
        assert_eq!(sessions[2].is_death, true);
    }

    #[test]
    fn test_estimate_t4_t5_breakdown() {
        // Zero kills
        assert_eq!(estimate_t4_t5_breakdown(0, 0.0), (0, 0));
        assert_eq!(estimate_t4_t5_breakdown(100, 0.0), (0, 0));

        // All T4: 1000 kills * 10 KP = 10,000 KP
        let (t4, t5) = estimate_t4_t5_breakdown(1000, 10_000.0);
        assert_eq!(t4, 1000);
        assert_eq!(t5, 0);

        // All T5: 1000 kills * 20 KP = 20,000 KP
        let (t4, t5) = estimate_t4_t5_breakdown(1000, 20_000.0);
        assert_eq!(t4, 0);
        assert_eq!(t5, 1000);

        // 50/50 mix: 500 T4 (5,000 KP) + 500 T5 (10,000 KP) = 15,000 KP
        let (t4, t5) = estimate_t4_t5_breakdown(1000, 15_000.0);
        assert_eq!(t4, 500);
        assert_eq!(t5, 500);

        // Clamping lower bound (T1-T3 kills or low KP)
        let (t4, t5) = estimate_t4_t5_breakdown(1000, 5_000.0);
        assert_eq!(t4, 1000);
        assert_eq!(t5, 0);

        // Clamping upper bound (super high KP)
        let (t4, t5) = estimate_t4_t5_breakdown(1000, 25_000.0);
        assert_eq!(t4, 0);
        assert_eq!(t5, 1000);
    }

    #[test]
    fn test_compute_pvp_dashboard_analytics_hourly_and_daily() {
        let r1 = BattleRecord {
            battle_type: "pvp".into(),
            time_vn: "2026-11-13 09:15:00".into(),
            time_raw: 1794561300000000,
            primary_commander_id: 198,
            primary_commander_name: "Liu Che".into(),
            secondary_commander_id: 140,
            secondary_commander_name: "Joan Prime".into(),
            kp_gained: 150_000.0,
            kp_lost: 100_000.0,
            dead_dealt: 500,
            severely_wounded_dealt: 9500, // 10,000 kills dealt (150k KP -> 5000 T4, 5000 T5)
            dead_taken: 200,
            severely_wounded_taken: 4800, // 5,000 kills taken
            ..Default::default()
        };

        let r2 = BattleRecord {
            battle_type: "pvp".into(),
            time_vn: "2026-11-13 09:45:00".into(),
            time_raw: 1794563100000000,
            primary_commander_id: 198,
            primary_commander_name: "Liu Che".into(),
            secondary_commander_id: 140,
            secondary_commander_name: "Joan Prime".into(),
            kp_gained: 200_000.0,
            kp_lost: 50_000.0,
            dead_dealt: 1000,
            severely_wounded_dealt: 9000, // 10,000 kills dealt
            dead_taken: 100,
            severely_wounded_taken: 1900, // 2,000 kills taken
            ..Default::default()
        };

        let r3 = BattleRecord {
            battle_type: "pvp".into(),
            time_vn: "2026-11-13 14:20:00".into(),
            time_raw: 1794579600000000,
            primary_commander_id: 595,
            primary_commander_name: "Sun Tzu (P)".into(),
            secondary_commander_id: 545,
            secondary_commander_name: "Bai Qi".into(),
            kp_gained: 50_000.0,
            kp_lost: 25_000.0,
            dead_dealt: 500,
            severely_wounded_dealt: 2000, // 2500 kills dealt
            dead_taken: 100,
            severely_wounded_taken: 900,  // 1000 kills taken
            ..Default::default()
        };

        let r_pve = BattleRecord {
            battle_type: "barbarian".into(),
            time_vn: "2026-11-13 09:30:00".into(),
            ..Default::default()
        };
        let r4 = BattleRecord {
            battle_type: "pvp".into(),
            time_vn: "2026-11-15 09:00:00".into(),
            ..Default::default()
        };

        // Test hourly single-day analytics
        let hourly = compute_pvp_dashboard_analytics(&[r1.clone(), r2.clone(), r3.clone(), r_pve.clone()], true);
        assert_eq!(hourly.total_battles, 3);
        assert_eq!(hourly.kills_dealt, 22_500);
        assert_eq!(hourly.kills_taken, 8_000);
        assert_eq!(hourly.kp_gained, 400_000.0);
        assert_eq!(hourly.kp_lost, 175_000.0);
        assert!(hourly.is_hourly);
        assert!(hourly.top_march.is_some());
        assert_eq!(hourly.timeline.len(), 24);
        assert_eq!(hourly.timeline[0].label, "00:00");
        assert_eq!(hourly.timeline[9].label, "09:00");
        assert_eq!(hourly.timeline[9].battle_count, 2);
        assert_eq!(hourly.timeline[9].kills_dealt, 20_000);
        assert_eq!(hourly.timeline[10].battle_count, 0);
        assert_eq!(hourly.timeline[10].kills_dealt, 0);
        assert_eq!(hourly.timeline[14].label, "14:00");
        assert_eq!(hourly.timeline[14].battle_count, 1);
        assert_eq!(hourly.timeline[14].kills_dealt, 2_500);

        // Test daily multi-day analytics
        let daily = compute_pvp_dashboard_analytics(&[r1, r2, r3, r4, r_pve], false);
        assert_eq!(daily.total_battles, 4);
        assert!(!daily.is_hourly);
        assert_eq!(daily.timeline.len(), 3);
        assert_eq!(daily.timeline[0].battle_count, 3);
        assert_eq!(daily.timeline[0].kills_dealt, 22_500);
        assert_eq!(daily.timeline[1].label, "11/14");
        assert_eq!(daily.timeline[1].battle_count, 0);
        assert_eq!(daily.timeline[1].kills_dealt, 0);
        assert_eq!(daily.timeline[2].label, "11/15");
        assert_eq!(daily.timeline[2].battle_count, 1);
    }

    #[test]
    fn test_compute_healing_summary_calculations() {
        use crate::model::ItemDrop;

        // r1: 1,000 T4 Infantry wounded, Richard I (Infantry), power_lost = 4,000 (4 power per T4)
        let r1 = BattleRecord {
            battle_type: "pvp".into(),
            primary_commander_id: 8, // Richard I -> Infantry
            severely_wounded_taken: 1_000,
            power_lost: 4_000,
            items: vec![
                // 10x 60m heal speedup = 600m
                ItemDrop {
                    itype: 2,
                    sub_type: 96,
                    value: 10,
                    ..Default::default()
                },
                // 50,000 Food pack
                ItemDrop {
                    itype: 1,
                    sub_type: 1,
                    value: 50_000,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        // VIP 0, 0% buff, 0 helps
        let summary_vip0 = compute_healing_summary(&[r1.clone()], 0.0, 0, 0);
        assert_eq!(summary_vip0.total_severely_wounded, 1_000);
        assert_eq!(summary_vip0.t4_count, 1_000);
        assert_eq!(summary_vip0.t5_count, 0);
        // T4 Infantry: 120 Food, 120 Wood, 0 Stone, 8 Gold
        assert_eq!(summary_vip0.food_needed, 120_000);
        assert_eq!(summary_vip0.wood_needed, 120_000);
        assert_eq!(summary_vip0.stone_needed, 0);
        assert_eq!(summary_vip0.gold_needed, 8_000);
        assert_eq!(summary_vip0.total_rss_needed, 248_000);
        assert_eq!(summary_vip0.base_speedup_seconds, 3_000);
        assert_eq!(summary_vip0.buffed_speedup_seconds, 3_000);
        assert_eq!(summary_vip0.final_speedup_seconds, 3_000);
        assert_eq!(summary_vip0.vip_discount_pct, 0.0);
        assert_eq!(summary_vip0.farmed_heal_speedup_seconds, 600 * 60);
        assert!(summary_vip0.speedup_coverage_pct > 100.0);
        assert_eq!(summary_vip0.farmed_food, 50_000);
        assert_eq!(summary_vip0.net_food, 50_000 - 120_000);

        // VIP 16: 10% discount
        let summary_vip16 = compute_healing_summary(&[r1.clone()], 0.0, 0, 16);
        assert_eq!(summary_vip16.vip_discount_pct, 10.0);
        assert_eq!(summary_vip16.food_needed, 108_000);
        assert_eq!(summary_vip16.wood_needed, 108_000);
        assert_eq!(summary_vip16.gold_needed, 7_200);
        assert_eq!(summary_vip16.total_rss_needed, 223_200);

        // VIP 18: 15% discount
        let summary_vip18 = compute_healing_summary(&[r1], 0.0, 0, 18);
        assert_eq!(summary_vip18.vip_discount_pct, 15.0);
        assert_eq!(summary_vip18.food_needed, 102_000);
        assert_eq!(summary_vip18.wood_needed, 102_000);
        assert_eq!(summary_vip18.gold_needed, 6_800);
        assert_eq!(summary_vip18.total_rss_needed, 210_800);

        // User test case: 41,462 severely wounded (T4: 11,132, T5: 30,330)
        // 110% healing speed bonus (1.10), 30 helps
        // Expected final healing time: 14h 47m 17s = 53,237 seconds
        let r_t4 = BattleRecord {
            battle_type: "barbarian".into(),
            primary_commander_id: 8,
            severely_wounded_taken: 11_132,
            power_lost: 11_132 * 4, // 100% T4
            ..Default::default()
        };
        let r_t5 = BattleRecord {
            battle_type: "fort_combat".into(),
            primary_commander_id: 8,
            severely_wounded_taken: 30_330,
            power_lost: 30_330 * 10, // 100% T5
            ..Default::default()
        };
        let user_summary = compute_healing_summary(&[r_t4, r_t5], 1.10, 30, 0);
        assert_eq!(user_summary.total_severely_wounded, 41_462);
        assert_eq!(user_summary.t4_count, 11_132);
        assert_eq!(user_summary.t5_count, 30_330);
        // Base time = 11,132 * 3 + 30,330 * 4 = 33,396 + 121,320 = 154,716s
        // Buffed time @ 110% = 154,716 / 2.10 = 73,674.2857s
        // After 30 helps (applyHelp): 73,674.2857 * (0.99)^30 = 53,237s = 14h 47m 17s
        assert_eq!(user_summary.final_speedup_seconds, 53_237);
        assert_eq!(user_summary.final_speedup_seconds / 3600, 14);
        assert_eq!((user_summary.final_speedup_seconds % 3600) / 60, 47);
        assert_eq!(user_summary.final_speedup_seconds % 60, 17);
    }

