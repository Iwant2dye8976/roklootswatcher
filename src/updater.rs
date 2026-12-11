use serde::{Deserialize, Serialize};
use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, Emitter};

pub const GITHUB_REPO: &str = "Iwant2dye8976/roklootswatcher";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_notes: String,
    pub release_name: String,
    pub published_at: String,
    pub download_url: Option<String>,
    pub sha256_url: Option<String>,
    pub asset_name: Option<String>,
    pub is_installer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProgress {
    pub percent: f64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub status: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[allow(dead_code)]
    size: u64,
}

/// Parses semantic version tags like "v2.21.0" or "2.21.0" into numeric triples
pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let cleaned = v.trim().trim_start_matches('v');
    let parts: Vec<&str> = cleaned.split('.').collect();
    if parts.len() < 3 {
        return None;
    }
    let major = parts[0].parse::<u64>().ok()?;
    let minor = parts[1].parse::<u64>().ok()?;
    // Handle suffix like "0-beta" or "0"
    let patch_str = parts[2].split('-').next().unwrap_or("0");
    let patch = patch_str.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let cur = match parse_semver(current) {
        Some(v) => v,
        None => return false,
    };
    let lat = match parse_semver(latest) {
        Some(v) => v,
        None => return false,
    };

    lat > cur
}

/// Checks the latest GitHub release for roklootswatcher
pub fn check_for_updates(current_version: &str) -> Result<UpdateInfo, String> {
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        GITHUB_REPO
    );

    let resp = ureq::get(&url)
        .set("User-Agent", "roklootswatcher-updater")
        .set("Accept", "application/vnd.github.v3+json")
        .timeout(std::time::Duration::from_secs(10))
        .call()
        .map_err(|e| format!("Failed to connect to GitHub update server: {}", e))?;

    let release: GitHubRelease = resp
        .into_json()
        .map_err(|e| format!("Failed to parse release metadata: {}", e))?;

    let latest_version = release.tag_name.trim().trim_start_matches('v').to_string();
    let has_update = is_newer_version(current_version, &latest_version);

    // Find best asset:
    // If running from an installed path (e.g. Program Files) or setup asset exists, prefer setup or portable exe
    let mut selected_asset: Option<&GitHubAsset> = None;
    let mut sha256_url: Option<String> = None;

    // Check if we are running in an installed directory or portable
    let is_running_installer = if let Ok(exe) = env::current_exe() {
        let path_str = exe.to_string_lossy().to_lowercase();
        path_str.contains("program files")
    } else {
        false
    };

    for asset in &release.assets {
        let name_lower = asset.name.to_lowercase();
        if name_lower.ends_with(".sha256") || name_lower.contains("sha256sums") {
            sha256_url = Some(asset.browser_download_url.clone());
        }
    }

    if is_running_installer {
        // Look for setup installer asset first
        selected_asset = release.assets.iter().find(|a| {
            let n = a.name.to_lowercase();
            n.ends_with(".exe") && (n.contains("setup") || n.contains("installer"))
        });
    }

    // If no setup found or running portable, pick rok_watcher.exe or any .exe
    if selected_asset.is_none() {
        selected_asset = release.assets.iter().find(|a| {
            let n = a.name.to_lowercase();
            n == "rok_watcher.exe" || (n.ends_with(".exe") && !n.contains("setup") && !n.contains("installer"))
        });
    }

    // Fallback: any .exe asset
    if selected_asset.is_none() {
        selected_asset = release.assets.iter().find(|a| a.name.to_lowercase().ends_with(".exe"));
    }

    let (download_url, asset_name, is_installer) = match selected_asset {
        Some(a) => {
            let n = a.name.to_lowercase();
            let is_inst = n.contains("setup") || n.contains("installer");
            (Some(a.browser_download_url.clone()), Some(a.name.clone()), is_inst)
        }
        None => (None, None, false),
    };

    Ok(UpdateInfo {
        current_version: current_version.to_string(),
        latest_version,
        has_update,
        release_notes: release.body.unwrap_or_default(),
        release_name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        published_at: release.published_at.unwrap_or_default(),
        download_url,
        sha256_url,
        asset_name,
        is_installer,
    })
}

/// Validates that an update download or checksum URL uses HTTPS and points to the official GitHub repository/CDN.
pub fn validate_trusted_update_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
        || trimmed.contains('\\')
    {
        return Err("Invalid update URL: contains empty, whitespace, control, or backslash characters".to_string());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .ok_or_else(|| "Insecure update URL rejected: HTTPS is required".to_string())?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Invalid update URL authority".to_string());
    }
    let path_part = rest
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .strip_prefix(authority)
        .unwrap_or("");
    if path_part.split('/').any(|seg| seg == "..") {
        return Err("Invalid update URL: parent directory traversal rejected".to_string());
    }
    let allowed_repo_prefix = format!("https://github.com/{}/", GITHUB_REPO);
    let allowed = trimmed.starts_with(&allowed_repo_prefix)
        || trimmed.starts_with("https://objects.githubusercontent.com/")
        || trimmed.starts_with("https://release-assets.githubusercontent.com/");
    if !allowed {
        return Err("Untrusted update URL host rejected".to_string());
    }
    Ok(())
}

/// Parses SHA256SUMS file content to extract the hash matching the target asset name.
pub fn parse_sha256_from_content(content: &str, asset_name: Option<&str>) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let candidate_hash = parts[0].trim().to_lowercase();
        if candidate_hash.len() == 64 && candidate_hash.chars().all(|c| c.is_ascii_hexdigit()) {
            if let Some(target) = asset_name {
                let target_lower = target.to_lowercase();
                if parts.len() > 1 {
                    let file_part = parts[1].trim_start_matches('*').to_lowercase();
                    let file_base = file_part.rsplit(['/', '\\']).next().unwrap_or(&file_part);
                    if file_base == target_lower {
                        return Some(candidate_hash);
                    }
                } else if content.lines().filter(|l| !l.trim().is_empty()).count() == 1 {
                    return Some(candidate_hash);
                }
            } else {
                return Some(candidate_hash);
            }
        }
    }
    if asset_name.is_none() {
        // Fallback only when no specific asset_name was requested
        for word in content.split_whitespace() {
            let clean = word.trim().to_lowercase();
            if clean.len() == 64 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(clean);
            }
        }
    }
    None
}

/// Incremental SHA256 hasher (FIPS 180-4) without external subprocesses.
pub struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    block_len: usize,
    total_bytes: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            block: [0u8; 64],
            block_len: 0,
            total_bytes: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for (&k, &word) in Self::K.iter().zip(w.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(k).wrapping_add(word);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    pub fn update(&mut self, data: &[u8]) {
        let n = data.len();
        self.total_bytes = self.total_bytes.saturating_add(n as u64);
        let mut offset = 0;
        if self.block_len > 0 {
            let take = (64 - self.block_len).min(n);
            self.block[self.block_len..self.block_len + take].copy_from_slice(&data[..take]);
            self.block_len += take;
            offset += take;
            if self.block_len == 64 {
                Self::compress(&mut self.state, &self.block);
                self.block_len = 0;
            }
        }
        while offset + 64 <= n {
            let chunk: &[u8; 64] = data[offset..offset + 64].try_into().unwrap();
            Self::compress(&mut self.state, chunk);
            offset += 64;
        }
        if offset < n {
            let rem = n - offset;
            self.block[..rem].copy_from_slice(&data[offset..n]);
            self.block_len = rem;
        }
    }

    pub fn finalize(mut self) -> String {
        self.block[self.block_len] = 0x80;
        self.block_len += 1;
        if self.block_len > 56 {
            self.block[self.block_len..64].fill(0);
            Self::compress(&mut self.state, &self.block);
            self.block_len = 0;
        }
        self.block[self.block_len..56].fill(0);
        self.block[56..64].copy_from_slice(&(self.total_bytes.saturating_mul(8)).to_be_bytes());
        Self::compress(&mut self.state, &self.block);

        let mut hex = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{:08x}", word);
        }
        hex
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

/// Computes SHA256 checksum of a file on disk in-process (FIPS 180-4) without external subprocesses.
pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed to open file for SHA256: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];

    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Failed to read file for SHA256: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hasher.finalize())
}

/// Download an update file with progress reporting, verify SHA256 integrity, and apply it.
pub fn download_and_apply_update(
    app: &AppHandle,
    download_url: &str,
    is_installer: bool,
    sha256_url: Option<&str>,
    asset_name: Option<&str>,
) -> Result<(), String> {
    validate_trusted_update_url(download_url)?;
    let sha_url = sha256_url
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Missing SHA256SUMS URL; update aborted.".to_string())?;
    validate_trusted_update_url(sha_url)?;

    let current_exe = env::current_exe()
        .map_err(|e| format!("Failed to get current executable path: {}", e))?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Failed to get executable parent directory".to_string())?;

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(30))
        .build();

    let resp = agent
        .get(download_url)
        .set("User-Agent", "roklootswatcher-updater")
        .call()
        .map_err(|e| format!("Failed to download update: {}", e))?;

    let total_bytes: u64 = resp
        .header("Content-Length")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let temp_download_path = if is_installer {
        exe_dir.join("rok_watcher_setup_update.exe")
    } else {
        exe_dir.join("rok_watcher_update.exe")
    };

    let raw_file = File::create(&temp_download_path)
        .map_err(|e| format!("Failed to create temporary update file {:?}: {}", temp_download_path, e))?;
    let mut out_file = BufWriter::with_capacity(256 * 1024, raw_file);

    let mut reader = resp.into_reader();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut hasher = Sha256::new();
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    loop {
        let bytes_read = reader
            .read(&mut buffer)
            .map_err(|e| format!("Error while downloading stream: {}", e))?;
        if bytes_read == 0 {
            break;
        }

        let chunk = &buffer[..bytes_read];
        hasher.update(chunk);
        out_file
            .write_all(chunk)
            .map_err(|e| format!("Failed to write downloaded chunk: {}", e))?;

        downloaded_bytes += bytes_read as u64;

        if last_emit.elapsed() > std::time::Duration::from_millis(150) || downloaded_bytes == total_bytes {
            last_emit = std::time::Instant::now();
            let percent = if total_bytes > 0 {
                (downloaded_bytes as f64 / total_bytes as f64) * 100.0
            } else {
                0.0
            };

            let _ = app.emit(
                "updater://progress",
                UpdateProgress {
                    percent,
                    downloaded_bytes,
                    total_bytes,
                    status: "downloading".to_string(),
                },
            );
        }
    }

    out_file.flush().map_err(|e| format!("Flush failed: {}", e))?;
    drop(out_file);

    // Verify SHA256 integrity (fail-closed) using the in-stream hash (single pass, no 2nd disk read)
    let _ = app.emit(
        "updater://progress",
        UpdateProgress {
            percent: 100.0,
            downloaded_bytes,
            total_bytes: downloaded_bytes,
            status: "verifying_checksum".to_string(),
        },
    );

    let sha_resp = agent
        .get(sha_url)
        .set("User-Agent", "roklootswatcher-updater")
        .call()
        .map_err(|e| {
            let _ = fs::remove_file(&temp_download_path);
            format!("Failed to download SHA256SUMS file: {}. Update aborted.", e)
        })?;

    let content = sha_resp.into_string().map_err(|e| {
        let _ = fs::remove_file(&temp_download_path);
        format!("Failed to read SHA256SUMS response: {}. Update aborted.", e)
    })?;

    let expected_hash = parse_sha256_from_content(&content, asset_name).ok_or_else(|| {
        let _ = fs::remove_file(&temp_download_path);
        "Could not locate matching SHA256 checksum in SHA256SUMS. Update aborted.".to_string()
    })?;

    let actual_hash = hasher.finalize();

    if !actual_hash.eq_ignore_ascii_case(&expected_hash) {
        let _ = fs::remove_file(&temp_download_path);
        return Err(format!(
            "SHA256 checksum mismatch! Expected: {}, Computed: {}. Update aborted.",
            expected_hash, actual_hash
        ));
    }

    let _ = app.emit(
        "updater://progress",
        UpdateProgress {
            percent: 100.0,
            downloaded_bytes,
            total_bytes: downloaded_bytes,
            status: "ready_to_install".to_string(),
        },
    );

    // Apply update
    if is_installer {
        // Run installer and exit
        let _ = Command::new(&temp_download_path).spawn().map_err(|e| {
            format!("Failed to launch installer {:?}: {}", temp_download_path, e)
        })?;
        crate::tauri_app::shutdown_app_gracefully(app);
    } else {
        // Standalone EXE swap:
        // Create a batch script that waits for current process to terminate, replaces the exe, and starts it
        let current_pid = std::process::id();
        let bat_path = exe_dir.join("rok_update_runner.bat");

        let bat_script = format!(
            "@echo off\r\n\
             setlocal\r\n\
             cd /d \"{work_dir}\"\r\n\
             :wait_loop\r\n\
             tasklist /FI \"PID eq {pid}\" 2>NUL | find /I \"{pid}\" >NUL\r\n\
             if not errorlevel 1 (\r\n\
                 timeout /T 1 /NOBREAK >NUL\r\n\
                 goto wait_loop\r\n\
             )\r\n\
             timeout /T 1 /NOBREAK >NUL\r\n\
             move /Y \"{temp_exe}\" \"{target_exe}\" >NUL\r\n\
             if errorlevel 1 (\r\n\
                 timeout /T 2 /NOBREAK >NUL\r\n\
                 move /Y \"{temp_exe}\" \"{target_exe}\" >NUL\r\n\
             )\r\n\
             start \"\" \"{target_exe}\"\r\n\
             del /F /Q \"%~f0\" >NUL 2>&1\r\n\
             exit\r\n",
            work_dir = exe_dir.to_string_lossy(),
            pid = current_pid,
            temp_exe = temp_download_path.to_string_lossy(),
            target_exe = current_exe.to_string_lossy(),
        );

        fs::write(&bat_path, bat_script)
            .map_err(|e| format!("Failed to create updater helper script: {}", e))?;

        // Launch helper detached in background
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            Command::new("cmd")
                .current_dir(exe_dir)
                .args(["/C", &bat_path.to_string_lossy()])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Failed to execute updater helper script: {}", e))?;
        }
        #[cfg(not(windows))]
        {
            Command::new("sh")
                .current_dir(exe_dir)
                .args(["-c", &bat_path.to_string_lossy()])
                .spawn()
                .map_err(|e| format!("Failed to execute updater script: {}", e))?;
        }

        crate::tauri_app::shutdown_app_gracefully(app);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_semver() {
        assert_eq!(parse_semver("v2.21.0"), Some((2, 21, 0)));
        assert_eq!(parse_semver("2.21.0"), Some((2, 21, 0)));
        assert_eq!(parse_semver("v1.0.5-beta"), Some((1, 0, 5)));
        assert_eq!(parse_semver("invalid"), None);
    }

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("2.21.0", "2.21.1"));
        assert!(is_newer_version("2.21.0", "2.22.0"));
        assert!(is_newer_version("2.21.0", "3.0.0"));
        assert!(!is_newer_version("2.21.0", "2.21.0"));
        assert!(!is_newer_version("2.21.1", "2.21.0"));
        assert!(!is_newer_version("3.0.0", "2.25.0"));
    }

    #[test]
    fn test_parse_sha256_from_content() {
        let sample = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  rok_watcher.exe\n\
                      1111111111111111111111111111111111111111111111111111111111111111  rok_setup.exe\n";
        assert_eq!(
            parse_sha256_from_content(sample, Some("rok_watcher.exe")),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string())
        );
        assert_eq!(
            parse_sha256_from_content(sample, Some("rok_setup.exe")),
            Some("1111111111111111111111111111111111111111111111111111111111111111".to_string())
        );
        assert_eq!(
            parse_sha256_from_content("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", None),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string())
        );
    }

    #[test]
    fn test_compute_file_sha256() {
        let dir = std::env::temp_dir();
        let empty_path = dir.join(format!("rok_sha256_empty_{}.tmp", std::process::id()));
        let abc_path = dir.join(format!("rok_sha256_abc_{}.tmp", std::process::id()));
        let b55_path = dir.join(format!("rok_sha256_55_{}.tmp", std::process::id()));
        let b56_path = dir.join(format!("rok_sha256_56_{}.tmp", std::process::id()));
        let b64_path = dir.join(format!("rok_sha256_64_{}.tmp", std::process::id()));
        fs::write(&empty_path, b"").unwrap();
        fs::write(&abc_path, b"abc").unwrap();
        fs::write(&b55_path, vec![b'a'; 55]).unwrap();
        fs::write(&b56_path, vec![b'a'; 56]).unwrap();
        fs::write(&b64_path, vec![b'a'; 64]).unwrap();
        assert_eq!(
            compute_file_sha256(&empty_path).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            compute_file_sha256(&abc_path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            compute_file_sha256(&b55_path).unwrap(),
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
        );
        assert_eq!(
            compute_file_sha256(&b56_path).unwrap(),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
        assert_eq!(
            compute_file_sha256(&b64_path).unwrap(),
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
        );
        for p in [empty_path, abc_path, b55_path, b56_path, b64_path] {
            let _ = fs::remove_file(p);
        }
    }

    #[test]
    fn test_validate_trusted_update_url() {
        assert!(validate_trusted_update_url("https://github.com/Iwant2dye8976/roklootswatcher/releases/download/v2.24.10/rok_watcher.exe").is_ok());
        assert!(validate_trusted_update_url("https://objects.githubusercontent.com/github-production-release-asset-2e65be/123").is_ok());
        assert!(validate_trusted_update_url("http://github.com/Iwant2dye8976/roklootswatcher/releases/download/v2.24.10/rok_watcher.exe").is_err());
        assert!(validate_trusted_update_url("https://evil.example.com/rok_watcher.exe").is_err());
        assert!(validate_trusted_update_url("https://github.com/other/repo/releases/download/v1/a.exe").is_err());
        assert!(validate_trusted_update_url("https://github.com/Iwant2dye8976/roklootswatcher/../../other/repo/releases/download/v1/a.exe").is_err());
        assert!(validate_trusted_update_url("https://github.com\\Iwant2dye8976\\roklootswatcher\\a.exe").is_err());
        assert!(validate_trusted_update_url("https://github.com@evil.com/Iwant2dye8976/roklootswatcher/a.exe").is_err());
    }

    #[test]
    fn test_parse_sha256_rejects_unmatched_asset_fallback() {
        let sample = "1111111111111111111111111111111111111111111111111111111111111111  other_asset.exe\n";
        assert_eq!(parse_sha256_from_content(sample, Some("rok_watcher.exe")), None);
    }

    #[test]
    fn test_streaming_sha256_matches_file() {
        let payload: Vec<u8> = (0..10_000).map(|i| (i % 251) as u8).collect();
        let path = std::env::temp_dir().join(format!("rok_sha256_stream_{}.tmp", std::process::id()));
        fs::write(&path, &payload).unwrap();

        let mut hasher = Sha256::new();
        for chunk in payload.chunks(137) {
            hasher.update(chunk);
        }
        let streamed = hasher.finalize();
        let from_file = compute_file_sha256(&path).unwrap();
        let _ = fs::remove_file(path);

        assert_eq!(streamed, from_file);
    }
}
