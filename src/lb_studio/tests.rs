use super::*;

    use self::assets::sanitize_filename;
    use self::bundle::{BundleHeader, UNITYFS_MAGIC};
    use self::repack::build_unityfs_bundle;

    fn make_rgba_image(w: u32, h: u32, color: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_pixel(w, h, color)
    }

    /// Build a minimal Unity SerializedFile v17 containing a single RGBA32 Texture2D.
    fn build_minimal_serialized_texture(path_id: i64, name: &str, img: &RgbaImage) -> Vec<u8> {
        // Construct Texture2D object data matching encode_rgba32_from_image layout
        let mut name_buf = Vec::new();
        name_buf.extend_from_slice(&(name.len() as i32).to_le_bytes());
        name_buf.extend_from_slice(name.as_bytes());
        while name_buf.len() % 4 != 0 {
            name_buf.push(0);
        }
        let tex_obj = repack::encode_rgba32_from_image(&name_buf, img).unwrap();

        let unity_ver = b"2022.3.10f1\0";
        let mut meta = Vec::new();
        // header placeholder (20 bytes for v17)
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes()); // target platform
        meta.push(0); // enable_type_tree = false
        meta.extend_from_slice(&1i32.to_le_bytes()); // type_count = 1
        meta.extend_from_slice(&28i32.to_le_bytes()); // class_id = Texture2D
        meta.push(0); // is_stripped
        meta.extend_from_slice(&0u16.to_le_bytes()); // script_type_index
        meta.extend_from_slice(&[0u8; 16]); // old_type_hash

        // object_count = 1
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&path_id.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes()); // byte_start = 0
        meta.extend_from_slice(&(tex_obj.len() as u32).to_le_bytes()); // byte_size
        meta.extend_from_slice(&0i32.to_le_bytes()); // type_id = 0

        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        let mut full = meta;
        full.extend_from_slice(&tex_obj);
        let file_size = full.len() as u32;

        full[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        full[4..8].copy_from_slice(&file_size.to_be_bytes());
        full[8..12].copy_from_slice(&17u32.to_be_bytes()); // version 17
        full[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());
        full[16] = 0; // little-endian object data
        full
    }

    #[test]
    fn test_fit_image_modes() {
        let src = make_rgba_image(10, 20, Rgba([255, 0, 0, 255]));
        // Exact match works even in strict
        let exact = fit_image(&src, 10, 20, "strict").unwrap();
        assert_eq!(exact.dimensions(), (10, 20));

        // Strict mismatch returns error
        assert!(fit_image(&src, 20, 20, "strict").is_err());

        // Stretch, contain, cover produce target dimensions
        assert_eq!(fit_image(&src, 32, 16, "stretch").unwrap().dimensions(), (32, 16));
        assert_eq!(fit_image(&src, 32, 16, "contain").unwrap().dimensions(), (32, 16));
        assert_eq!(fit_image(&src, 32, 16, "cover").unwrap().dimensions(), (32, 16));

        // Unknown fit mode errors
        assert!(fit_image(&src, 32, 16, "bogus").is_err());
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("hero:icon/1*?.png"), "hero_icon_1__.png");
        assert_eq!(sanitize_filename("   "), "unnamed");
    }

    #[test]
    fn test_find_bundle_starts_prefers_non_zero() {
        let mut data = vec![0u8; 32];
        data[0..8].copy_from_slice(UNITYFS_MAGIC);
        data[16..24].copy_from_slice(UNITYFS_MAGIC);
        assert_eq!(find_bundle_starts(&data), vec![16]);

        let mut at_zero = vec![0u8; 16];
        at_zero[0..8].copy_from_slice(UNITYFS_MAGIC);
        assert_eq!(find_bundle_starts(&at_zero), vec![0]);
    }

    #[test]
    fn test_composited_texture_and_revert() {
        let mut bundle = LoadedBundle::default();
        let orig = make_rgba_image(16, 16, Rgba([10, 20, 30, 255]));
        bundle.original_textures.insert("100".to_string(), orig);
        bundle.sprites.push(LbSpriteMeta {
            path_id: "200".to_string(),
            name: "icon".to_string(),
            texture_path_id: "100".to_string(),
            x: 2,
            y: 3,
            width: 4,
            height: 4,
        });
        bundle.staged_sprites.insert(
            "200".to_string(),
            StagedSprite {
                texture_path_id: "100".to_string(),
                x: 2,
                y: 3,
                width: 4,
                height: 4,
                image: make_rgba_image(4, 4, Rgba([200, 100, 50, 255])),
            },
        );
        let composited = build_composited_texture(&bundle, "100").unwrap();
        assert_eq!(*composited.get_pixel(0, 0), Rgba([10, 20, 30, 255]));
        assert_eq!(*composited.get_pixel(2, 3), Rgba([200, 100, 50, 255]));

        let state = Mutex::new(bundle);
        let reverted_url = revert_staged_impl("200", "100", &state).unwrap();
        assert!(reverted_url.starts_with("data:image/png;base64,"));
        let guard = state.lock().unwrap();
        let clean = build_composited_texture(&guard, "100").unwrap();
        assert_eq!(*clean.get_pixel(2, 3), Rgba([10, 20, 30, 255]));
    }

    #[test]
    fn test_unityfs_bundle_open_stage_repack_and_batch_roundtrip() {
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        let img = make_rgba_image(8, 8, Rgba([12, 34, 56, 255]));
        let sf_bytes = build_minimal_serialized_texture(42, "atlas_test", &img);

        let header = BundleHeader {
            format: 6,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.10f1".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x42,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&header, &[("CAB-test".to_string(), 4, sf_bytes)]);
        let lb_path = tmp_dir.join("test_bundle.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        // Test scan_lb_folder_impl
        let scanned = scan_lb_folder_impl(tmp_dir.to_str().unwrap()).unwrap();
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].name, "test_bundle.lb");

        // Test open_lb_file_impl
        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.textures.len(), 1);
        assert_eq!(summary.textures[0].path_id, "42");
        assert_eq!(summary.textures[0].name, "atlas_test");
        assert_eq!(summary.textures[0].width, 8);
        assert_eq!(summary.textures[0].height, 8);

        // Stage a replacement PNG and repack
        let custom_png = tmp_dir.join("replacement.png");
        let new_img = make_rgba_image(8, 8, Rgba([250, 200, 100, 255]));
        new_img.save(&custom_png).unwrap();

        let preview = stage_texture_replacement_impl(
            "42",
            custom_png.to_str().unwrap(),
            "strict",
            &state,
        )
        .unwrap();
        assert_eq!(preview.target_width, 8);

        let repacked_path = tmp_dir.join("repacked.lb");
        let repack_res = repack_lb_impl(repacked_path.to_str().unwrap(), true, &state).unwrap();
        assert_eq!(repack_res.replaced_count, 1);
        assert!(has_lb_backup_impl(lb_path.to_str().unwrap()));

        // Re-open repacked bundle and verify pixel color changed
        let state2 = Mutex::new(LoadedBundle::default());
        let summary2 = open_lb_file_impl(repacked_path.to_str().unwrap(), &state2).unwrap();
        assert_eq!(summary2.textures.len(), 1);
        let guard2 = state2.lock().unwrap();
        let reloaded_tex = guard2.original_textures.get("42").unwrap();
        assert_eq!(*reloaded_tex.get_pixel(0, 0), Rgba([250, 200, 100, 255]));

        // Test batch extract
        let extract_dir = tmp_dir.join("out_pngs");
        let batch_res = batch_extract_impl(
            vec![repacked_path.to_string_lossy().to_string()],
            extract_dir.to_string_lossy().to_string(),
            2,
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(batch_res.files_processed, 1);
        assert_eq!(batch_res.pngs_saved, 1);
        assert!(extract_dir.join("atlas_test_42.png").exists());

        // Test restore backup
        let msg = restore_lb_backup_impl(lb_path.to_str().unwrap()).unwrap();
        assert!(msg.contains("Restored"));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_repack_rejects_malformed_and_legacy_unity_versions_without_panic() {
        let img = make_rgba_image(4, 4, Rgba([1, 2, 3, 255]));
        let mut map = HashMap::new();
        map.insert(1, img.clone());

        // Truncated SerializedFile must return Err, never panic
        assert!(repack::patch_serialized_file_with_images(&[0u8; 64], &map, "2022.3.10f1").is_err());
        assert!(repack::encode_rgba32_from_image(&[255, 255, 255, 255], &img).is_err());

        // Legacy Unity < 2022.2 must return Err rather than emitting a 2022.2+ header
        let sf = build_minimal_serialized_texture(1, "legacy", &img);
        let mut legacy_sf = sf.clone();
        // Overwrite "2022.3.10f1" at offset 20 with "2019.4.28f1" (same length)
        legacy_sf[20..31].copy_from_slice(b"2019.4.28f1");
        let err = repack::patch_serialized_file_with_images(&legacy_sf, &map, "2019.4.28f1")
            .unwrap_err();
        assert!(err.contains("2022.2+"));
    }

    #[test]
    fn test_save_png_if_absent_does_not_overwrite_existing() {
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_race_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let out = tmp_dir.join("dup.png");

        let img1 = make_rgba_image(4, 4, Rgba([10, 20, 30, 255]));
        let img2 = make_rgba_image(4, 4, Rgba([200, 10, 10, 255]));
        assert!(assets::save_png_if_absent(&img1, &out));
        assert!(!assets::save_png_if_absent(&img2, &out));

        let loaded = image::open(&out).unwrap().to_rgba8();
        assert_eq!(*loaded.get_pixel(0, 0), Rgba([10, 20, 30, 255]));
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_bench_lb_studio_open_and_batch_extract() {
        use std::time::Instant;
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_perf_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        // Build a 4-texture 512x512 gradient bundle (non-uniform pixels so PNG compression works realistically)
        let mut grad = RgbaImage::new(512, 512);
        for (x, y, px) in grad.enumerate_pixels_mut() {
            *px = Rgba([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8, 255]);
        }

        let mut nodes = Vec::new();
        for i in 0..4i64 {
            let sf = build_minimal_serialized_texture(100 + i, &format!("atlas_{i}"), &grad);
            nodes.push((format!("CAB-tex-{i}"), 4u32, sf));
        }
        let header = BundleHeader {
            format: 6,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.10f1".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x42,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&header, &nodes);
        let lb_path = tmp_dir.join("multi_atlas.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let t0 = Instant::now();
        for _ in 0..3 {
            let state = Mutex::new(LoadedBundle::default());
            let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
            assert_eq!(summary.textures.len(), 4);
        }
        println!("\n[BENCH-REL] lb_open_file (4x 512x512 textures): {:?}", t0.elapsed() / 3);

        let out_dir = tmp_dir.join("batch_out");
        let t1 = Instant::now();
        let res = batch_extract_impl(
            vec![lb_path.to_string_lossy().to_string()],
            out_dir.to_string_lossy().to_string(),
            4,
            true,
            |_| {},
        )
        .unwrap();
        assert_eq!(res.pngs_saved, 4);
        println!("[BENCH-REL] lb_batch_extract (4x 512x512 textures): {:?}", t1.elapsed());

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_sprite_pixel_rect_rounds_fractional_coords() {
        // Real fractional SpriteAtlas rects observed in ui_texture_alliance_merge.lb
        assert_eq!(
            assets::sprite_pixel_rect((660.0, 698.0, 145.0, 255.99998), 1024, 1024),
            Some((660, 70, 145, 256))
        );
        assert_eq!(
            assets::sprite_pixel_rect((472.0, 0.0, 25.999998, 32.0), 512, 512),
            Some((472, 480, 26, 32))
        );
        assert_eq!(
            assets::sprite_pixel_rect((874.0, 176.0, 29.0, 31.999998), 1024, 1024),
            Some((874, 816, 29, 32))
        );
        // Out-of-bounds rect clamps to None
        assert_eq!(
            assets::sprite_pixel_rect((1024.0, 0.0, 10.0, 10.0), 1024, 1024),
            None
        );
    }

    #[test]
    fn test_repack_preserves_multibundle_and_dup_prefix_and_chunks() {
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_multi_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();

        // Bundle 1: large enough (> 256 KB) to require multiple 128 KB blocks
        let mut grad1 = RgbaImage::new(300, 300);
        for (x, y, px) in grad1.enumerate_pixels_mut() {
            *px = Rgba([(x % 256) as u8, (y % 256) as u8, 42, 255]);
        }
        let sf1 = build_minimal_serialized_texture(101, "tex_one", &grad1);
        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.62f3".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x243,
            blocks_info_offset: 0,
        };
        let b1 = build_unityfs_bundle(&hdr, &[("CAB-1".to_string(), 4, sf1)]);

        // Bundle 2: second concatenated UnityFS bundle
        let img2 = make_rgba_image(8, 8, Rgba([10, 20, 30, 255]));
        let sf2 = build_minimal_serialized_texture(202, "tex_two", &img2);
        let b2 = build_unityfs_bundle(&hdr, &[("CAB-2".to_string(), 4, sf2)]);

        // Prepend a duplicate prefix of b1[..128] like real RoK .lb files
        let prefix_len = 128usize;
        let mut lb_bytes = Vec::new();
        lb_bytes.extend_from_slice(&b1[..prefix_len]);
        lb_bytes.extend_from_slice(&b1);
        lb_bytes.extend_from_slice(&b2);

        let in_lb = tmp_dir.join("multi.lb");
        let out_lb = tmp_dir.join("multi_out.lb");
        fs::write(&in_lb, &lb_bytes).unwrap();

        // Replace texture in bundle 1 AND texture in bundle 2
        let mut repl = HashMap::new();
        repl.insert(101, make_rgba_image(300, 300, Rgba([99, 88, 77, 255])));
        repl.insert(202, make_rgba_image(8, 8, Rgba([200, 150, 100, 255])));
        let (count, _) = repack::repack_lb_with_images(&in_lb, &out_lb, &repl).unwrap();
        assert_eq!(count, 2);

        let out_bytes = fs::read(&out_lb).unwrap();
        // Duplicate prefix must match the repacked first bundle's start
        assert_eq!(&out_bytes[..prefix_len], &out_bytes[prefix_len..prefix_len * 2]);

        // ParsedBundle on first bundle should have 0x200 alignment flag set
        let parsed1 = bundle::try_parse_bundle(&out_bytes, prefix_len).unwrap();
        assert_ne!(parsed1.header.flags & 0x200, 0);

        // Both textures from both bundles must still be present and updated
        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(out_lb.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.textures.len(), 2);
        let guard = state.lock().unwrap();
        assert_eq!(
            *guard.original_textures.get("101").unwrap().get_pixel(0, 0),
            Rgba([99, 88, 77, 255])
        );
        assert_eq!(
            *guard.original_textures.get("202").unwrap().get_pixel(0, 0),
            Rgba([200, 150, 100, 255])
        );

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_encode_rgba32_preserves_original_texture_metadata() {
        let img = make_rgba_image(4, 4, Rgba([1, 2, 3, 255]));
        // Build a baseline Texture2D object, then customize m_ForcedFallbackFormat, m_Aniso, m_LightmapFormat, m_ColorSpace
        let mut name_buf = Vec::new();
        name_buf.extend_from_slice(&(4i32).to_le_bytes());
        name_buf.extend_from_slice(b"test");
        let mut orig = repack::encode_rgba32_from_image(&name_buf, &img).unwrap();
        let name_end = 8usize;
        // m_ForcedFallbackFormat at name_end..name_end+4 -> 4
        orig[name_end..name_end + 4].copy_from_slice(&4i32.to_le_bytes());
        // m_Aniso is at name_end + 4 + 4 + 24 + 4 + 4 + 4 + 4 + 4 + 4 = name_end + 56
        let aniso_off = name_end + 56;
        orig[aniso_off..aniso_off + 4].copy_from_slice(&16i32.to_le_bytes());
        // m_LightmapFormat at aniso_off + 20, m_ColorSpace at aniso_off + 24
        orig[aniso_off + 20..aniso_off + 24].copy_from_slice(&6i32.to_le_bytes());
        orig[aniso_off + 24..aniso_off + 28].copy_from_slice(&0i32.to_le_bytes());

        let img2 = make_rgba_image(4, 4, Rgba([9, 8, 7, 255]));
        let patched = repack::encode_rgba32_from_image(&orig, &img2).unwrap();
        assert_eq!(
            i32::from_le_bytes(patched[name_end..name_end + 4].try_into().unwrap()),
            4
        );
        assert_eq!(
            i32::from_le_bytes(patched[aniso_off..aniso_off + 4].try_into().unwrap()),
            16
        );
        assert_eq!(
            i32::from_le_bytes(patched[aniso_off + 20..aniso_off + 24].try_into().unwrap()),
            6
        );
        assert_eq!(
            i32::from_le_bytes(patched[aniso_off + 24..aniso_off + 28].try_into().unwrap()),
            0
        );
    }

    #[test]
    fn test_mesh_decode_and_get_mesh_data() {
        // Construct a minimal Unity 2022.3 Mesh object (1 triangle, 3 vertices, Float32 positions)
        let mut mesh_obj = Vec::new();
        let name = b"tri_mesh";
        mesh_obj.extend_from_slice(&(name.len() as i32).to_le_bytes());
        mesh_obj.extend_from_slice(name);
        while mesh_obj.len() % 4 != 0 {
            mesh_obj.push(0);
        }
        // m_SubMeshes: count = 1
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes()); // firstByte
        mesh_obj.extend_from_slice(&3u32.to_le_bytes()); // indexCount
        mesh_obj.extend_from_slice(&0i32.to_le_bytes()); // topology = Triangles
        mesh_obj.extend_from_slice(&0u32.to_le_bytes()); // baseVertex
        mesh_obj.extend_from_slice(&0u32.to_le_bytes()); // firstVertex
        mesh_obj.extend_from_slice(&3u32.to_le_bytes()); // vertexCount
        mesh_obj.extend_from_slice(&[0u8; 24]); // localAABB
        // m_Shapes (4 empty vecs)
        mesh_obj.extend_from_slice(&[0u8; 16]);
        // m_BindPose, m_BoneNameHashes, m_RootBoneNameHash, m_BonesAABB, m_VariableBoneCountWeights
        mesh_obj.extend_from_slice(&[0u8; 20]);
        // m_MeshCompression..m_KeepIndices
        mesh_obj.extend_from_slice(&[0u8; 4]);
        // m_IndexFormat = 0 (UInt16)
        mesh_obj.extend_from_slice(&0i32.to_le_bytes());
        // m_IndexBuffer: 6 bytes (0, 1, 2) + 2 align
        mesh_obj.extend_from_slice(&6i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u16.to_le_bytes());
        mesh_obj.extend_from_slice(&1u16.to_le_bytes());
        mesh_obj.extend_from_slice(&2u16.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8; 2]);
        // m_VertexData: vertexCount = 3, 1 channel (stream=0, off=0, fmt=0 Float32, dim=3)
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8, 0u8, 0u8, 3u8]);
        // vdata: 3 vertices * 12 bytes = 36 bytes
        mesh_obj.extend_from_slice(&36i32.to_le_bytes());
        for p in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            mesh_obj.extend_from_slice(&p.to_le_bytes());
        }

        // Wrap in SerializedFile v17
        let unity_ver = b"2022.3.10f1\0";
        let mut meta = Vec::new();
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&1i32.to_le_bytes());
        meta.extend_from_slice(&43i32.to_le_bytes()); // CLASS_ID_MESH
        meta.push(0);
        meta.extend_from_slice(&0u16.to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&777i64.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        meta.extend_from_slice(&(mesh_obj.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes());
        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        meta.extend_from_slice(&mesh_obj);
        let file_size = meta.len() as u32;
        meta[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        meta[4..8].copy_from_slice(&file_size.to_be_bytes());
        meta[8..12].copy_from_slice(&17u32.to_be_bytes());
        meta[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());

        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.10f1".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x242,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&hdr, &[("CAB-mesh".to_string(), 4, meta)]);
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_mesh_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let lb_path = tmp_dir.join("mesh_only.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.textures.len(), 0);
        assert_eq!(summary.meshes.len(), 1);
        assert_eq!(summary.meshes[0].name, "tri_mesh");
        assert_eq!(summary.meshes[0].vertex_count, 3);
        assert_eq!(summary.meshes[0].triangle_count, 1);

        let data = get_mesh_data_impl("777", &state).unwrap();
        assert_eq!(data.vertices.len(), 9);
        assert_eq!(data.normals.len(), 9); // computed normals
        assert_eq!(data.indices, vec![0, 1, 2]);

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_ezfastbin_mesh_decode() {
        // Construct a minimal TextAsset (class_id = 49) with an ezfastbin payload
        let mut body = vec![0u8; 88];
        let voff: u64 = 88;
        let vcnt: u32 = 3;
        let vstride: u32 = 16; // 12 bytes pos + 4 bytes extra
        let vsize: u32 = vcnt * vstride;
        let ioff: u64 = voff + vsize as u64;
        let icnt: u32 = 3;
        let isize: u32 = icnt * 2;

        body[0..8].copy_from_slice(&voff.to_le_bytes());
        body[8..16].copy_from_slice(&ioff.to_le_bytes());
        body[56..60].copy_from_slice(&vsize.to_le_bytes());
        body[60..64].copy_from_slice(&vcnt.to_le_bytes());
        body[64..68].copy_from_slice(&vstride.to_le_bytes());
        body[72..76].copy_from_slice(&isize.to_le_bytes());
        body[76..80].copy_from_slice(&icnt.to_le_bytes());
        body[84..88].copy_from_slice(&1u32.to_le_bytes());

        for p in [
            [0.0f32, 0.0, 0.0],
            [2.0f32, 0.0, 0.0],
            [0.0f32, 2.0, 0.0],
        ] {
            for c in p {
                body.extend_from_slice(&c.to_le_bytes());
            }
            body.extend_from_slice(&0u32.to_le_bytes());
        }
        for idx in [0u16, 1, 2] {
            body.extend_from_slice(&idx.to_le_bytes());
        }
        // 40-byte submesh + 20-byte footer
        let sm_off = body.len();
        body.resize(sm_off + 60, 0);
        body[16..24].copy_from_slice(&((sm_off + 40) as u64).to_le_bytes()); // o2_off
        let s18 = (body.len() - 20) as u32;
        body[88..92].copy_from_slice(&1u32.to_le_bytes());
        body[92..96].copy_from_slice(&s18.to_le_bytes());

        let mut script = Vec::new();
        script.extend_from_slice(&14u32.to_le_bytes());
        script.extend_from_slice(b"ezfastbin\0");
        script.extend_from_slice(&0.01f32.to_le_bytes());
        script.extend_from_slice(&s18.to_le_bytes());
        script.extend_from_slice(&body);

        let mut text_obj = Vec::new();
        let name = b"ez_tri";
        text_obj.extend_from_slice(&(name.len() as i32).to_le_bytes());
        text_obj.extend_from_slice(name);
        while text_obj.len() % 4 != 0 {
            text_obj.push(0);
        }
        text_obj.extend_from_slice(&(script.len() as i32).to_le_bytes());
        text_obj.extend_from_slice(&script);

        let unity_ver = b"2022.3.62f3\0";
        let mut meta = Vec::new();
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&1i32.to_le_bytes());
        meta.extend_from_slice(&49i32.to_le_bytes()); // CLASS_ID_TEXT_ASSET
        meta.push(0);
        meta.extend_from_slice(&0u16.to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&888i64.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        meta.extend_from_slice(&(text_obj.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes());
        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        meta.extend_from_slice(&text_obj);
        let file_size = meta.len() as u32;
        meta[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        meta[4..8].copy_from_slice(&file_size.to_be_bytes());
        meta[8..12].copy_from_slice(&17u32.to_be_bytes());
        meta[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());

        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.62f3".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x242,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&hdr, &[("CAB-ez".to_string(), 4, meta)]);
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_ez_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let lb_path = tmp_dir.join("ez_mesh.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let state = Mutex::new(LoadedBundle::default());
        let summary = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        assert_eq!(summary.meshes.len(), 1);
        assert_eq!(summary.meshes[0].name, "ez_tri");
        assert_eq!(summary.meshes[0].vertex_count, 3);
        assert_eq!(summary.meshes[0].triangle_count, 1);

        let data = get_mesh_data_impl("888", &state).unwrap();
        assert_eq!(data.indices, vec![0, 1, 2]);
        assert_eq!(data.vertices[3], 2.0);

        // Stage deletion of ezfastbin mesh and repack
        let deleted = stage_delete_meshes_impl(&["888".to_string()], &state).unwrap();
        assert_eq!(deleted, vec!["888".to_string()]);
        let repacked_path = tmp_dir.join("ez_mesh_deleted.lb");
        let repack_res = repack_lb_impl(repacked_path.to_str().unwrap(), false, &state).unwrap();
        assert_eq!(repack_res.replaced_count, 1);

        // Re-open repacked bundle and verify zero-area degenerate mesh
        let state2 = Mutex::new(LoadedBundle::default());
        let summary2 = open_lb_file_impl(repacked_path.to_str().unwrap(), &state2).unwrap();
        assert_eq!(summary2.meshes.len(), 1);
        assert_eq!(summary2.meshes[0].vertex_count, 3);
        assert_eq!(summary2.meshes[0].triangle_count, 1);
        let data2 = get_mesh_data_impl("888", &state2).unwrap();
        assert!(data2.vertices.iter().all(|&v| v == 0.0));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_delete_unity_mesh_repack_roundtrip() {
        let mut mesh_obj = Vec::new();
        let name = b"big_mesh";
        mesh_obj.extend_from_slice(&(name.len() as i32).to_le_bytes());
        mesh_obj.extend_from_slice(name);
        while mesh_obj.len() % 4 != 0 {
            mesh_obj.push(0);
        }
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes());
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&0i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u32.to_le_bytes());
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8; 24]);
        mesh_obj.extend_from_slice(&[0u8; 16]);
        mesh_obj.extend_from_slice(&[0u8; 20]);
        mesh_obj.extend_from_slice(&[0u8; 4]);
        mesh_obj.extend_from_slice(&0i32.to_le_bytes());
        mesh_obj.extend_from_slice(&6i32.to_le_bytes());
        mesh_obj.extend_from_slice(&0u16.to_le_bytes());
        mesh_obj.extend_from_slice(&1u16.to_le_bytes());
        mesh_obj.extend_from_slice(&2u16.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8; 2]);
        mesh_obj.extend_from_slice(&3u32.to_le_bytes());
        mesh_obj.extend_from_slice(&1i32.to_le_bytes());
        mesh_obj.extend_from_slice(&[0u8, 0u8, 0u8, 3u8]);
        mesh_obj.extend_from_slice(&36i32.to_le_bytes());
        for p in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0] {
            mesh_obj.extend_from_slice(&p.to_le_bytes());
        }

        let unity_ver = b"2022.3.62f3\0";
        let mut meta = Vec::new();
        meta.extend_from_slice(&[0u8; 20]);
        meta.extend_from_slice(unity_ver);
        meta.extend_from_slice(&5i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&1i32.to_le_bytes());
        meta.extend_from_slice(&43i32.to_le_bytes());
        meta.push(0);
        meta.extend_from_slice(&0u16.to_le_bytes());
        meta.extend_from_slice(&[0u8; 16]);
        meta.extend_from_slice(&1i32.to_le_bytes());
        while meta.len() % 4 != 0 {
            meta.push(0);
        }
        meta.extend_from_slice(&999i64.to_le_bytes());
        meta.extend_from_slice(&0u32.to_le_bytes());
        meta.extend_from_slice(&(mesh_obj.len() as u32).to_le_bytes());
        meta.extend_from_slice(&0i32.to_le_bytes());
        let data_offset = (meta.len() + 7) & !7;
        while meta.len() < data_offset {
            meta.push(0);
        }
        let metadata_size = (meta.len() - 20) as u32;
        meta.extend_from_slice(&mesh_obj);
        let file_size = meta.len() as u32;
        meta[0..4].copy_from_slice(&metadata_size.to_be_bytes());
        meta[4..8].copy_from_slice(&file_size.to_be_bytes());
        meta[8..12].copy_from_slice(&17u32.to_be_bytes());
        meta[12..16].copy_from_slice(&(data_offset as u32).to_be_bytes());

        let hdr = BundleHeader {
            format: 8,
            player_version: "5.x.x".to_string(),
            engine_version: "2022.3.62f3".to_string(),
            size: 0,
            compressed_size: 0,
            uncompressed_size: 0,
            flags: 0x242,
            blocks_info_offset: 0,
        };
        let bundle_bytes = build_unityfs_bundle(&hdr, &[("CAB-m".to_string(), 4, meta)]);
        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_delm_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let lb_path = tmp_dir.join("unity_mesh.lb");
        fs::write(&lb_path, &bundle_bytes).unwrap();

        let state = Mutex::new(LoadedBundle::default());
        let _ = open_lb_file_impl(lb_path.to_str().unwrap(), &state).unwrap();
        stage_delete_meshes_impl(&["999".to_string()], &state).unwrap();
        let out_lb = tmp_dir.join("unity_mesh_out.lb");
        let res = repack_lb_impl(out_lb.to_str().unwrap(), false, &state).unwrap();
        assert_eq!(res.replaced_count, 1);

        let state2 = Mutex::new(LoadedBundle::default());
        let summary2 = open_lb_file_impl(out_lb.to_str().unwrap(), &state2).unwrap();
        assert_eq!(summary2.meshes[0].name, "big_mesh");
        let data2 = get_mesh_data_impl("999", &state2).unwrap();
        assert!(data2.vertices.iter().all(|&v| v == 0.0));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_crop_sprite_rgba_masks_overlapping_neighbor() {
        let mut atlas = RgbaImage::new(10, 10);
        for py in 0..10 {
            for px in 0..10 {
                if px + py < 10 {
                    atlas.put_pixel(px, py, Rgba([255, 0, 0, 255]));
                } else {
                    atlas.put_pixel(px, py, Rgba([0, 0, 255, 255]));
                }
            }
        }
        let tris = vec![[(0.0_f32, 0.0_f32), (10.0, 0.0), (0.0, 10.0)]];
        let cropped = crop_sprite_rgba(&atlas, 0, 0, 10, 10, Some(&tris)).unwrap();
        assert_eq!(cropped.get_pixel(1, 1).0, [255, 0, 0, 255]);
        assert_eq!(cropped.get_pixel(8, 8).0, [0, 0, 0, 0]);
    }

    #[test]
    fn test_export_png_impl_applies_sprite_mesh_mask() {
        let mut atlas = RgbaImage::new(10, 10);
        for py in 0..10 {
            for px in 0..10 {
                atlas.put_pixel(px, py, Rgba([20, 200, 40, 255]));
            }
        }
        let mut bundle = LoadedBundle::default();
        bundle.original_textures.insert("1".to_string(), atlas);
        bundle.sprites.push(LbSpriteMeta {
            path_id: "2".to_string(),
            name: "masked_spr".to_string(),
            texture_path_id: "1".to_string(),
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        });
        bundle.sprite_masks.insert(
            "2".to_string(),
            vec![[(0.0_f32, 0.0_f32), (5.0, 0.0), (0.0, 5.0)]],
        );

        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_mask_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let out_png = tmp_dir.join("masked.png");
        let state = Mutex::new(bundle);
        export_png_impl("sprite", "2", out_png.to_str().unwrap(), &state).unwrap();

        let exported = image::open(&out_png).unwrap().to_rgba8();
        assert_eq!(exported.get_pixel(1, 1).0, [20, 200, 40, 255]);
        assert_eq!(exported.get_pixel(8, 8).0, [0, 0, 0, 0]);
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_detect_alpha_islands_and_virtual_slicing() {
        let mut tex = RgbaImage::new(32, 32);
        // Island 1: (2, 2) .. (7, 7) -> 5x5 = 25 px
        for py in 2..7 {
            for px in 2..7 {
                tex.put_pixel(px, py, Rgba([255, 0, 0, 255]));
            }
        }
        // Island 2: (16, 16) .. (22, 22) -> 6x6 = 36 px
        for py in 16..22 {
            for px in 16..22 {
                tex.put_pixel(px, py, Rgba([0, 255, 0, 255]));
            }
        }
        // Noise speck: 2x2 = 4 px (< min_pixels=16)
        for py in 28..30 {
            for px in 2..4 {
                tex.put_pixel(px, py, Rgba([0, 0, 255, 255]));
            }
        }

        let islands = detect_alpha_islands(&tex, 8, 16, 256);
        assert_eq!(islands, vec![(2, 2, 5, 5), (16, 16, 6, 6)]);

        let mut bundle = LoadedBundle::default();
        bundle.original_textures.insert("99".to_string(), tex);
        let state = Mutex::new(bundle);

        let virt_islands =
            slice_texture_virtual_sprites_impl("99", "islands", 4, 4, &state).unwrap();
        assert_eq!(virt_islands.len(), 2);
        assert!(virt_islands[0].path_id.starts_with("virt:99:"));

        let virt_grid = slice_texture_virtual_sprites_impl("99", "grid", 2, 2, &state).unwrap();
        assert_eq!(virt_grid.len(), 4);
        assert_eq!((virt_grid[0].x, virt_grid[0].y, virt_grid[0].width, virt_grid[0].height), (0, 0, 16, 16));

        let cleared = slice_texture_virtual_sprites_impl("99", "clear", 1, 1, &state).unwrap();
        assert!(cleared.is_empty());
    }

    #[test]
    fn test_rename_and_batch_export_selected_sprites_sanitizes_colon() {
        let mut tex = RgbaImage::new(16, 16);
        for py in 0..16 {
            for px in 0..16 {
                tex.put_pixel(px, py, Rgba([10, 120, 220, 255]));
            }
        }
        let mut bundle = LoadedBundle::default();
        bundle.original_textures.insert("77".to_string(), tex);
        bundle.sprites.push(LbSpriteMeta {
            path_id: "virt:77:1".to_string(),
            name: "frame_one".to_string(),
            texture_path_id: "77".to_string(),
            x: 0,
            y: 0,
            width: 8,
            height: 8,
        });
        bundle.sprites.push(LbSpriteMeta {
            path_id: "virt:77:2".to_string(),
            name: "frame_two".to_string(),
            texture_path_id: "77".to_string(),
            x: 8,
            y: 8,
            width: 8,
            height: 8,
        });

        let state = Mutex::new(bundle);
        let renamed = rename_sprite_impl("virt:77:1", "custom_part_A", &state).unwrap();
        assert_eq!(renamed.name, "custom_part_A");

        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_bexp_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        let saved = export_selected_sprites_impl(
            &["virt:77:1".to_string(), "virt:77:2".to_string()],
            tmp_dir.to_str().unwrap(),
            &state,
        )
        .unwrap();
        assert_eq!(saved, 2);
        assert!(tmp_dir.join("custom_part_A_virt_77_1.png").exists());
        assert!(tmp_dir.join("frame_two_virt_77_2.png").exists());
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_stage_and_revert_material_prop() {
        let mut bundle = LoadedBundle::default();
        bundle.materials.insert(
            "555".to_string(),
            DecodedMaterial {
                path_id: 555,
                name: "AvatarFrame_250_Ani_Material".to_string(),
                big_endian: false,
                texture_path_id: None,
                props: vec![self::assets::MaterialProp {
                    name: "_Cutoff".to_string(),
                    kind: "float".to_string(),
                    offset: 64,
                    values: vec![0.1],
                }],
            },
        );
        let state = Mutex::new(bundle);
        stage_material_prop_impl("555", 64, vec![0.45], &state).unwrap();
        {
            let guard = state.lock().unwrap();
            let patches = guard.staged_byte_patches.get(&555).unwrap();
            assert_eq!(patches.len(), 1);
            assert_eq!(patches[0].0, 64);
            assert_eq!(patches[0].1, 0.45_f32.to_le_bytes());
        }
        revert_material_impl("555", &state).unwrap();
        assert!(state.lock().unwrap().staged_byte_patches.is_empty());
    }

    #[test]
    fn test_text_asset_stage_export_and_revert() {
        let mut bundle = LoadedBundle::default();
        bundle.text_assets.insert(
            "888".to_string(),
            DecodedTextAsset {
                path_id: 888,
                name: "ui_AvatarFrameAnim_01.atlas".to_string(),
                bytes: b"page.png\nsize: 512,512\n".to_vec(),
                is_text: true,
            },
        );
        let state = Mutex::new(bundle);

        let c1 = get_text_asset_content_impl("888", &state).unwrap();
        assert!(c1.is_text);
        assert_eq!(c1.text.as_deref(), Some("page.png\nsize: 512,512\n"));

        stage_text_asset_impl("888", "page.png\nsize: 1024,1024\n".to_string(), &state).unwrap();
        let c2 = get_text_asset_content_impl("888", &state).unwrap();
        assert_eq!(c2.text.as_deref(), Some("page.png\nsize: 1024,1024\n"));

        let tmp_dir = std::env::temp_dir().join(format!("rok_lb_ta_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let out_file = tmp_dir.join("out.atlas");
        export_text_asset_impl("888", out_file.to_str().unwrap(), &state).unwrap();
        assert_eq!(
            fs::read_to_string(&out_file).unwrap(),
            "page.png\nsize: 1024,1024\n"
        );

        revert_text_asset_impl("888", &state).unwrap();
        let c3 = get_text_asset_content_impl("888", &state).unwrap();
        assert_eq!(c3.text.as_deref(), Some("page.png\nsize: 512,512\n"));
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_parse_and_edit_spine_36_skel() {
        let mut skel_bytes = Vec::new();
        // hash "abc" (varint len = 4)
        skel_bytes.push(4);
        skel_bytes.extend_from_slice(b"abc");
        // version "3.6.53" (varint len = 7)
        skel_bytes.push(7);
        skel_bytes.extend_from_slice(b"3.6.53");
        // width=100.0, height=200.0
        skel_bytes.extend_from_slice(&100.0_f32.to_be_bytes());
        skel_bytes.extend_from_slice(&200.0_f32.to_be_bytes());
        // nonessential = true, fps = 30.0, images = "" (1)
        skel_bytes.push(1);
        skel_bytes.extend_from_slice(&30.0_f32.to_be_bytes());
        skel_bytes.push(1);
        // 1 bone: "root" (5)
        skel_bytes.push(1);
        skel_bytes.push(5);
        skel_bytes.extend_from_slice(b"root");
        for f in [0.0_f32, 10.0, 20.0, 1.0, 1.0, 0.0, 0.0, 0.0] {
            skel_bytes.extend_from_slice(&f.to_be_bytes());
        }
        skel_bytes.push(0); // transformMode
        skel_bytes.extend_from_slice(&0i32.to_be_bytes()); // color

        let summary = skel::parse_skel_summary(&skel_bytes).unwrap();
        assert_eq!(summary.version, "3.6.53");
        assert_eq!(summary.width, 100.0);
        assert_eq!(summary.fps, Some(30.0));
        assert_eq!(summary.bones.len(), 1);
        assert_eq!(summary.bones[0].name, "root");
        assert_eq!(summary.bones[0].x, 10.0);

        let edited = skel::apply_skel_edits(
            &skel_bytes,
            &[
                (summary.fps_offset.unwrap(), 60.0),
                (summary.bones[0].float_offset + 4, 42.5),
            ],
        )
        .unwrap();
        let summary2 = skel::parse_skel_summary(&edited).unwrap();
        assert_eq!(summary2.fps, Some(60.0));
        assert_eq!(summary2.bones[0].x, 42.5);
    }

