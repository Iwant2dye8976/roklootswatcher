use std::path::PathBuf;
use serde::{Deserialize, Serialize};

use super::{FilterMode, SpeedupUnit};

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
pub(super) mod secret_store {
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
pub(super) mod secret_store {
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
