use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use super::api::format_cloud_error;
use super::{validate_supabase_credentials, CloudAuthResult, CloudUserInfo};

pub fn parse_params(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let trimmed = raw.trim_start_matches('?').trim_start_matches('#');
    for pair in trimmed.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let key = urlencoding_decode(k);
            let val = urlencoding_decode(v);
            map.insert(key, val);
        }
    }
    map
}

pub(super) fn urlencoding_decode(s: &str) -> String {
    let mut bytes_out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..=i + 2]).unwrap_or(""), 16) {
                bytes_out.push(byte);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            bytes_out.push(b' ');
            i += 1;
            continue;
        }
        bytes_out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes_out).to_string()
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LoopbackTokenOutcome {
    Success {
        access_token: String,
        refresh_token: String,
    },
    Error {
        status_code: u16,
        message: String,
    },
}

pub(crate) fn process_loopback_token_request(
    req_str: &str,
    expected_state: &str,
) -> LoopbackTokenOutcome {
    let mut origin_valid = true;
    for line in req_str.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("origin:") {
            let val = line[7..].trim();
            if !val.is_empty()
                && val != "null"
                && !val.starts_with("http://127.0.0.1:")
                && !val.starts_with("http://localhost:")
            {
                origin_valid = false;
            }
        }
    }

    if !origin_valid {
        return LoopbackTokenOutcome::Error {
            status_code: 403,
            message: "Yêu cầu xác thực không hợp lệ (origin mismatch)".to_string(),
        };
    }

    let query_str = req_str
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|path| path.split_once('?').map(|(_, q)| q))
        .unwrap_or("");

    let mut params = parse_params(query_str);
    if !params.contains_key("access_token") {
        if let Some((_, body)) = req_str.split_once("\r\n\r\n") {
            let body_params = parse_params(body.trim());
            for (k, v) in body_params {
                params.entry(k).or_insert(v);
            }
        } else if let Some((_, body)) = req_str.split_once("\n\n") {
            let body_params = parse_params(body.trim());
            for (k, v) in body_params {
                params.entry(k).or_insert(v);
            }
        }
    }
    let received_state = params
        .get("app_state")
        .or_else(|| params.get("state"))
        .map(|s| s.as_str())
        .unwrap_or("");

    if expected_state.is_empty() || received_state != expected_state {
        return LoopbackTokenOutcome::Error {
            status_code: 403,
            message: "CSRF state token không khớp hoặc bị thiếu".to_string(),
        };
    }

    if let Some(err) = params.get("error_description").or_else(|| params.get("error")) {
        return LoopbackTokenOutcome::Error {
            status_code: 400,
            message: format!("Đăng nhập thất bại: {}", err),
        };
    }

    let access_token = match params.get("access_token") {
        Some(tok) if !tok.is_empty() => tok.clone(),
        _ => {
            return LoopbackTokenOutcome::Error {
                status_code: 400,
                message: "Không nhận được access_token từ Google OAuth".to_string(),
            };
        }
    };

    let refresh_token = params.get("refresh_token").cloned().unwrap_or_default();

    LoopbackTokenOutcome::Success {
        access_token,
        refresh_token,
    }
}

#[cfg(windows)]
pub(super) fn generate_secure_state() -> String {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            hAlgorithm: *mut std::ffi::c_void,
            pbBuffer: *mut u8,
            cbBuffer: u32,
            dwFlags: u32,
        ) -> i32;
    }
    let mut buf = [0u8; 16];
    let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), 16, 2) };
    if status == 0 {
        buf.iter().map(|b| format!("{:02x}", b)).collect()
    } else {
        format!("{:016x}{:016x}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0), std::process::id())
    }
}

#[cfg(not(windows))]
pub(super) fn generate_secure_state() -> String {
    format!("{:016x}{:016x}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0), std::process::id())
}

pub(crate) fn render_oauth_callback_html() -> &'static str {
    r#"<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <title>RoK Loot Watcher - Login</title>
</head>
<body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;text-align:center;padding:60px 20px;background:#1e1e2e;color:#cdd6f4;line-height:1.6;">
  <div style="max-width:440px;margin:0 auto;background:#25273a;border:1px solid #363a4f;border-radius:12px;padding:32px 24px;box-shadow:0 8px 24px rgba(0,0,0,0.3);">
    <h2 id="title" style="color:#89b4fa;margin:0 0 12px 0;">RoK Loot Watcher</h2>
    <p id="msg" style="font-size:16px;margin:0 0 6px 0;">Đang đồng bộ đăng nhập...</p>
    <p id="sub" style="font-size:13px;color:#a6adc8;margin:0;">Completing sign-in...</p>
  </div>
  <script>
    const hash = window.location.hash ? window.location.hash.substring(1) : '';
    const search = window.location.search ? window.location.search.substring(1) : '';
    const fullParams = (hash && search) ? (hash + '&' + search) : (hash || search);
    const bodyStr = fullParams || 'error=empty_callback';
    fetch('/token', {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: bodyStr
    })
      .then(async res => {
        if (!res.ok) {
          const txt = await res.text();
          throw new Error(txt || ('HTTP ' + res.status));
        }
        document.getElementById('title').style.color = '#a6e3a1';
        document.getElementById('title').innerText = '✓ RoK Loot Watcher';
        document.getElementById('msg').innerText = 'Đăng nhập thành công! Bạn có thể đóng tab này và quay lại ứng dụng.';
        document.getElementById('sub').innerText = 'Sign-in successful! You may now close this tab and return to the app.';
      })
      .catch(err => {
        document.getElementById('title').style.color = '#f38ba8';
        document.getElementById('title').innerText = '✕ RoK Loot Watcher';
        document.getElementById('msg').innerText = 'Đăng nhập thất bại: ' + err.message;
        document.getElementById('sub').innerText = 'Bạn có thể đóng tab này và thử lại trong ứng dụng.';
      });
  </script>
</body>
</html>"#
}

pub(crate) fn render_oauth_cancel_html() -> &'static str {
    r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>RoK Loot Watcher</title></head><body style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;text-align:center;padding:60px 20px;background:#1e1e2e;color:#cdd6f4;line-height:1.6;"><div style="max-width:440px;margin:0 auto;background:#25273a;border:1px solid #363a4f;border-radius:12px;padding:32px 24px;box-shadow:0 8px 24px rgba(0,0,0,0.3);"><h2 style="color:#f38ba8;margin:0 0 12px 0;">RoK Loot Watcher</h2><p style="font-size:16px;margin:0 0 6px 0;">Đã hủy đăng nhập.</p><p style="font-size:13px;color:#a6adc8;margin:0;">Bạn có thể đóng tab này và quay lại ứng dụng.</p></div></body></html>"#
}

pub(super) fn read_http_request<R: Read>(stream: &mut R) -> String {
    let mut data = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;
    const MAX_REQ_BYTES: usize = 65536;

    while data.len() < MAX_REQ_BYTES {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                data.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let end = pos + 4;
                        header_end = Some(end);
                        let headers = String::from_utf8_lossy(&data[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_length = v.trim().parse::<usize>().unwrap_or(0);
                                }
                            }
                        }
                    } else if let Some(pos) = data.windows(2).position(|w| w == b"\n\n") {
                        let end = pos + 2;
                        header_end = Some(end);
                        let headers = String::from_utf8_lossy(&data[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_length = v.trim().parse::<usize>().unwrap_or(0);
                                }
                            }
                        }
                    }
                }
                if let Some(end) = header_end {
                    if data.len() >= end.saturating_add(content_length) {
                        break;
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                break;
            }
            Err(_) => break,
        }
    }

    String::from_utf8_lossy(&data).into_owned()
}

pub fn start_google_login(
    supabase_url: &str,
    anon_key: &str,
    cancel_signal: Option<&std::sync::atomic::AtomicBool>,
) -> Result<CloudAuthResult, String> {
    validate_supabase_credentials(supabase_url, anon_key)?;
    let base_url = supabase_url.trim().trim_end_matches('/');

    if let Some(cancel) = cancel_signal {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("Đã hủy đăng nhập Google".to_string());
        }
    }

    let listener = TcpListener::bind("127.0.0.1:8080")
        .or_else(|_| TcpListener::bind("127.0.0.1:0"))
        .map_err(|e| format!("Cannot bind local loopback listener: {}", e))?;
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(8080);
    listener.set_nonblocking(true).map_err(|e| format!("Nonblocking listener error: {}", e))?;

    let expected_state = generate_secure_state();
    // Embed expected_state as a query parameter in redirect_to so Supabase preserves it in the browser callback URL
    let redirect_uri = format!("http://127.0.0.1:{}/callback?app_state={}", port, expected_state);
    let auth_url = format!(
        "{}/auth/v1/authorize?provider=google&redirect_to={}&state={}&prompt=consent&access_type=offline",
        base_url,
        redirect_uri,
        expected_state
    );

    open::that(&auth_url).map_err(|e| format!("Failed to open browser: {}", e))?;

    let start_time = std::time::Instant::now();
    let timeout = Duration::from_secs(60);

    let (access_token, refresh_token) = loop {
        if let Some(cancel) = cancel_signal {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("Đã hủy đăng nhập Google".to_string());
            }
        }

        if start_time.elapsed() > timeout {
            return Err("Hết thời gian chờ đăng nhập Google (60s). Vui lòng thử lại.".to_string());
        }

        let (mut stream, _) = match listener.accept() {
            Ok(pair) => pair,
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            Err(e) => return Err(format!("Connection error: {}", e)),
        };

        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_nonblocking(false);

        let req_str = read_http_request(&mut stream);

        if req_str.starts_with("GET /callback") {
            let html = render_oauth_callback_html();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        } else if req_str.starts_with("GET /cancel") {
            let html = render_oauth_cancel_html();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                html.len(),
                html
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            return Err("Đã hủy đăng nhập Google".to_string());
        } else if req_str.starts_with("GET /token") || req_str.starts_with("POST /token") {
            match process_loopback_token_request(&req_str, &expected_state) {
                LoopbackTokenOutcome::Success { access_token: at, refresh_token: rt } => {
                    let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK";
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    break (at, rt);
                }
                LoopbackTokenOutcome::Error { status_code, message } => {
                    let reason = if status_code == 403 { "Forbidden" } else { "Bad Request" };
                    let resp = format!(
                        "HTTP/1.1 {} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        status_code,
                        reason,
                        message.len(),
                        message
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    return Err(format!("Đăng nhập thất bại: {}", message));
                }
            }
        }
    };

    if access_token.is_empty() {
        return Err("Không nhận được access_token từ Google OAuth".to_string());
    }

    let user_url = format!("{}/auth/v1/user", base_url);
    let user_resp: serde_json::Value = ureq::get(&user_url)
        .set("apikey", anon_key)
        .set("Authorization", &format!("Bearer {}", access_token))
        .call()
        .map_err(|e| format_cloud_error(e, "Xác thực tài khoản thất bại"))?
        .into_json()
        .map_err(|e| format!("Lỗi phân tích thông tin người dùng: {}", e))?;

    let id = user_resp
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing user ID in Supabase response".to_string())?
        .to_string();

    let email = user_resp
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("No Email")
        .to_string();

    let settings = user_resp
        .get("user_metadata")
        .or_else(|| user_resp.get("raw_user_meta_data"))
        .and_then(|m| m.get("rok_settings"))
        .and_then(|s| serde_json::from_value::<crate::model::UserCloudSettings>(s.clone()).ok());

    Ok(CloudAuthResult {
        access_token,
        refresh_token,
        user: CloudUserInfo { id, email, settings },
    })
}
