    use super::*;

    #[test]
    fn test_calculate_overlay_geometry_clamps_negative_coordinates_to_zero() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            offset_x: -50.0,
            offset_y: -100.0,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom.pos_x >= 0.0,
            "Calculated pos_x {} must not be negative",
            geom.pos_x
        );
        assert!(
            geom.pos_y >= 0.0,
            "Calculated pos_y {} must not be negative",
            geom.pos_y
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_with_custom_offsets() {
        let bounds = RoKWindowBounds {
            x: 100,
            y: 100,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            enabled: true,
            opacity: 0.8,
            text_color_hex: "#FFFFFF".into(),
            accent_color_hex: "#38BDF8".into(),
            filter: crate::model::FilterMode::AllRewards,
            offset_x: 250.0,
            offset_y: 150.0,
            width: 300.0,
            font_size: 12.0,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(geom.pos_x, 350.0);
        assert_eq!(geom.pos_y, 250.0);
        assert_eq!(geom.width, 300.0);
        assert!(geom.height >= 180.0);
    }

    #[test]
    fn test_calculate_overlay_geometry() {
        let bounds = RoKWindowBounds {
            x: 100,
            y: 50,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig::default();
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(geom.pos_x, 116.0);
        assert_eq!(geom.pos_y, 110.0);
        assert_eq!(geom.width, 240.0);
        assert!(geom.height >= 180.0);
    }

    #[test]
    fn test_calculate_overlay_geometry_height_fits_5_reports() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig::default();
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom.height >= 220.0,
            "Calculated overlay height {} is too small to fit 5 cards",
            geom.height
        );

        let mut cfg_max = cfg;
        cfg_max.font_size = 15.0;
        let geom_max = calculate_overlay_geometry(&bounds, &cfg_max, 1.0);
        assert!(
            geom_max.height >= 290.0,
            "Max font size height {} is too small to fit 5 cards",
            geom_max.height
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_clamps_to_prevent_bottom_overflow() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let mut cfg = crate::model::OverlayConfig {
            offset_y: 1000.0,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom.pos_y + geom.height <= bounds.height as f32,
            "Overlay bottom {} must not overflow game window height {}",
            geom.pos_y + geom.height,
            bounds.height
        );

        cfg.font_size = 15.0;
        let geom_large = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom_large.pos_y + geom_large.height <= bounds.height as f32,
            "Large font overlay bottom {} must not overflow game window height {}",
            geom_large.pos_y + geom_large.height,
            bounds.height
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_small_window() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 800,
            height: 500,
        };
        let cfg = crate::model::OverlayConfig::default();
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(geom.pos_x, 16.0);
        assert_eq!(geom.pos_y, 60.0);
        assert_eq!(geom.width, 240.0);
        assert!(geom.height >= 180.0);
    }

    #[test]
    fn test_is_rok_window_title() {
        assert!(is_rok_window_title("Rise of Kingdoms"));
        assert!(is_rok_window_title("Rise of Kingdoms Game"));
        assert!(!is_rok_window_title("Rise of Kingdoms Guide - Google Chrome"));
        assert!(!is_rok_window_title("Rise of Kingdoms Loots Watcher"));
        assert!(!is_rok_window_title("C:\\Program Files\\Rise of Kingdoms - File Explorer"));
        assert!(!is_rok_window_title("Other Game"));
    }

    #[test]
    fn test_compute_window_extended_style_preserves_hardware_transparency() {
        let style = compute_window_extended_style(0);
        assert_ne!(style & 0x00000020, 0, "Missing WS_EX_TRANSPARENT");
        assert_ne!(style & 0x00080000, 0, "Missing WS_EX_LAYERED");
        assert_ne!(style & 0x00000080, 0, "Missing WS_EX_TOOLWINDOW");
        assert_ne!(style & 0x00000008, 0, "Missing WS_EX_TOPMOST");
        assert_ne!(style & 0x08000000, 0, "Missing WS_EX_NOACTIVATE");
        assert_eq!(style & 0x00200000, 0, "WS_EX_NOREDIRECTIONBITMAP must not be present");
    }

    #[test]
    fn test_compute_webview_overlay_extended_style_preserves_hardware_transparency() {
        // Start with a mock window style containing WS_EX_APPWINDOW (0x00040000)
        let initial_style = 0x00040000;
        let style = compute_webview_overlay_extended_style(initial_style);
        assert_eq!(style & 0x00040000, 0, "WS_EX_APPWINDOW must be stripped");
        assert_ne!(style & 0x00000020, 0, "Missing WS_EX_TRANSPARENT");
        assert_ne!(style & 0x00080000, 0, "Missing WS_EX_LAYERED");
        assert_ne!(style & 0x00000080, 0, "Missing WS_EX_TOOLWINDOW");
        assert_ne!(style & 0x00000008, 0, "Missing WS_EX_TOPMOST");
        assert_ne!(style & 0x08000000, 0, "Missing WS_EX_NOACTIVATE");
    }

    #[test]
    fn test_determine_overlay_visibility_action_hides_when_rok_not_visible() {
        assert_eq!(
            determine_overlay_visibility_action(
                true,
                crate::model::OverlayDisplayMode::Cards,
                true,
                false
            ),
            OverlayVisibilityAction::Hide,
            "Overlay must hide when RoK is not visible"
        );

        assert_eq!(
            determine_overlay_visibility_action(
                true,
                crate::model::OverlayDisplayMode::Cards,
                false,
                false
            ),
            OverlayVisibilityAction::Hide,
            "Overlay must hide when RoK is not running"
        );

        assert_eq!(
            determine_overlay_visibility_action(
                false,
                crate::model::OverlayDisplayMode::Cards,
                true,
                true
            ),
            OverlayVisibilityAction::Hide,
            "Overlay must hide when disabled"
        );
    }

    #[test]
    fn test_determine_overlay_visibility_action_shows_only_when_rok_active_and_visible() {
        assert_eq!(
            determine_overlay_visibility_action(
                true,
                crate::model::OverlayDisplayMode::Cards,
                true,
                true
            ),
            OverlayVisibilityAction::Show,
            "Overlay must show when enabled, RoK is found and RoK is active & visible"
        );
    }

    #[test]
    fn test_determine_overlay_visibility_action_hides_when_mode_is_hidden() {
        assert_eq!(
            determine_overlay_visibility_action(
                true,
                crate::model::OverlayDisplayMode::Hidden,
                true,
                true
            ),
            OverlayVisibilityAction::Hide,
            "Overlay must hide when mode is Hidden even if enabled and RoK is active"
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_mini_hud() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::MiniHud,
            font_size: 14.0,
            width: 500.0,
            pinned_items: vec![],
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(geom.width, 500.0);
        assert!(
            geom.height >= 28.0 && geom.height <= 48.0,
            "MiniHud height {} must accommodate ribbon",
            geom.height
        );

        let cfg_narrow = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::MiniHud,
            width: 120.0,
            ..Default::default()
        };
        let geom_narrow = calculate_overlay_geometry(&bounds, &cfg_narrow, 1.0);
        assert_eq!(
            geom_narrow.width, 180.0,
            "MiniHud width must clamp to minimum 180.0"
        );
        assert!(
            geom_narrow.height > 36.0,
            "MiniHud height on narrow width must expand to support line wrap for pinned chips"
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_mini_hud_allocates_row_per_item_on_short_width() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        // 4 pinned items + 1 today_runs pill = 5 items total
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::MiniHud,
            font_size: 10.5,
            width: 180.0,
            pinned_items: vec![
                crate::model::PinnedItemKey::CatalogItem { itype: 1, isub: 2, canonical_name: "Gems".into() },
                crate::model::PinnedItemKey::CatalogItem { itype: 2, isub: 3, canonical_name: "Book of Covenant".into() },
                crate::model::PinnedItemKey::CatalogItem { itype: 2, isub: 4, canonical_name: "Arrow of Resistance".into() },
                crate::model::PinnedItemKey::SpeedupUniversal,
            ],
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(geom.width, 180.0);
        // On width 180, est_chips_per_row = 1.
        // 5 items * ~29px + 10px >= 140px.
        assert!(
            geom.height >= 140.0,
            "MiniHud height {} on shortest width (180px) must allocate sufficient height for all 5 rows so Battle Count and pinned items never clip",
            geom.height
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_combined() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::Combined,
            width: 350.0,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(
            geom.width, 350.0,
            "Combined mode width {} should match requested 350.0",
            geom.width
        );
        let cfg_narrow = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::Combined,
            width: 150.0,
            ..Default::default()
        };
        let geom_narrow = calculate_overlay_geometry(&bounds, &cfg_narrow, 1.0);
        assert_eq!(
            geom_narrow.width, 180.0,
            "Combined mode width must clamp to minimum 180.0"
        );
        assert!(
            geom.height > 200.0,
            "Combined mode height {} must accommodate ribbon + cards",
            geom.height
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_hidden() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::Hidden,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert_eq!(geom.height, 30.0);
        assert!(geom.width >= 180.0 && geom.width <= 750.0);
    }

    #[test]
    fn test_compute_layered_window_params_see_through() {
        let params = compute_layered_window_params(0.0);
        assert_eq!(params.cr_key, 0x00000000, "Color key must be pure black");
        assert_eq!(params.b_alpha, 255, "Alpha must be 255 for full brightness text");
        assert_eq!(params.flags, 1, "Must use LWA_COLORKEY");
    }

    #[test]
    fn test_compute_layered_window_params_partial_and_solid() {
        let p_mid = compute_layered_window_params(0.5);
        assert_eq!(p_mid.cr_key, 0x00000000);
        assert_eq!(p_mid.b_alpha, 208);
        assert_eq!(p_mid.flags, 1 | 2, "Must combine LWA_COLORKEY and LWA_ALPHA");

        let p_solid = compute_layered_window_params(1.0);
        assert_eq!(p_solid.cr_key, 0x00000000);
        assert_eq!(p_solid.b_alpha, 255);
        assert_eq!(p_solid.flags, 1 | 2);
    }

    #[test]
    fn test_calculate_overlay_physical_geometry_100_and_150_dpi() {
        let bounds = RoKWindowBounds {
            x: 100,
            y: 50,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::Cards,
            offset_x: 20.0,
            offset_y: 60.0,
            width: 240.0,
            font_size: 10.5,
            ..Default::default()
        };

        let phys_100 = calculate_overlay_physical_geometry(&bounds, &cfg, 1.0);
        assert_eq!(phys_100.pos_x, 120);
        assert_eq!(phys_100.pos_y, 110);
        assert_eq!(phys_100.width, 240);
        assert!(phys_100.height >= 250);

        let phys_150 = calculate_overlay_physical_geometry(&bounds, &cfg, 1.5);
        assert_eq!(phys_150.pos_x, 100 + 30);
        assert_eq!(phys_150.pos_y, 50 + 90);
        assert_eq!(phys_150.width, 360);
        assert!(
            phys_150.pos_x + phys_150.width as i32 <= bounds.x + bounds.width as i32,
            "150% DPI overlay must stay within physical right edge"
        );
        assert!(
            phys_150.pos_y + phys_150.height as i32 <= bounds.y + bounds.height as i32,
            "150% DPI overlay must stay within physical bottom edge"
        );
    }

    #[test]
    fn test_is_rok_active_and_visible_invalid_handle_returns_false() {
        let fake_hwnd = 0 as _;
        assert!(!is_rok_active_and_visible(fake_hwnd));
        assert!(!is_rok_active_and_visible_with_overlay(fake_hwnd, None));
        assert!(!is_rok_active_and_visible_with_overlay(fake_hwnd, Some(0 as _)));
    }

    #[test]
    fn test_calculate_overlay_physical_geometry_negative_monitor_coordinates() {
        let bounds = RoKWindowBounds {
            x: -1920,
            y: -120,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::MiniHud,
            offset_x: 16.0,
            offset_y: 40.0,
            width: 320.0,
            font_size: 11.0,
            ..Default::default()
        };
        let phys = calculate_overlay_physical_geometry(&bounds, &cfg, 1.25);
        assert_eq!(phys.pos_x, -1920 + 20);
        assert_eq!(phys.pos_y, -120 + 50);
        assert_eq!(phys.width, 400);
        assert!(
            phys.pos_x >= bounds.x && phys.pos_x + phys.width as i32 <= bounds.x + bounds.width as i32,
            "Physical geometry must clamp accurately on negative-coordinate secondary monitors"
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_cards_fits_5_min_height_reports() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        // 5 PvP cards * 68px (52px CommanderCardPair + 16px py-2) + 4 * 4px space-y-1 + 12px p-1.5 = 368px
        let cfg = crate::model::OverlayConfig::default();
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom.height >= 368.0,
            "Cards mode height {} must be >= 368px to prevent clipping the 5th PvP report",
            geom.height
        );

        let cfg_small_font = crate::model::OverlayConfig {
            font_size: 8.0,
            ..Default::default()
        };
        let geom_small = calculate_overlay_geometry(&bounds, &cfg_small_font, 1.0);
        assert!(
            geom_small.height >= 368.0,
            "Cards mode height {} at 8pt must still fit 5 68px PvP cards",
            geom_small.height
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_mini_hud_default_width_fits_all_wrapped_chips() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::MiniHud,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom.height >= 140.0,
            "MiniHud height {} at default 240px width must fit wrapped pinned chips without clipping",
            geom.height
        );
    }

    #[test]
    fn test_calculate_overlay_geometry_combined_fits_pinned_chips_and_5_reports() {
        let bounds = RoKWindowBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let cfg = crate::model::OverlayConfig {
            mode: crate::model::OverlayDisplayMode::Combined,
            ..Default::default()
        };
        let geom = calculate_overlay_geometry(&bounds, &cfg, 1.0);
        assert!(
            geom.height >= 450.0,
            "Combined mode height {} at default 240px width must fit wrapped pinned chips + 5 reports",
            geom.height
        );
    }

