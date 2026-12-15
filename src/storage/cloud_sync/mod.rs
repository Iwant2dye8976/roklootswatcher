pub mod api;
pub mod oauth;
pub mod worker;

#[cfg(test)]
mod tests;

pub use api::*;
pub use oauth::*;
pub use worker::*;

use serde::{Deserialize, Serialize};

pub const DEFAULT_SUPABASE_URL: &str = match option_env!("ROK_SUPABASE_URL") {
    Some(val) => val,
    None => "",
};
pub const DEFAULT_SUPABASE_ANON_KEY: &str = match option_env!("ROK_SUPABASE_ANON_KEY") {
    Some(val) => val,
    None => "",
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudUserInfo {
    pub id: String,
    pub email: String,
    #[serde(default)]
    pub settings: Option<crate::model::UserCloudSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudAuthResult {
    pub access_token: String,
    pub refresh_token: String,
    pub user: CloudUserInfo,
}

pub(crate) fn validate_supabase_credentials(supabase_url: &str, anon_key: &str) -> Result<(), String> {
    let trimmed_url = supabase_url.trim();
    let trimmed_key = anon_key.trim();
    if trimmed_url.is_empty() || trimmed_key.is_empty() {
        return Err("Chưa cấu hình Supabase URL hoặc Anon Key (thiếu thông tin kết nối Cloud).".to_string());
    }
    if !trimmed_url.starts_with("https://") && !trimmed_url.starts_with("http://") {
        return Err("Chưa cấu hình Supabase URL hợp lệ (Supabase URL must use http or https scheme).".to_string());
    }
    Ok(())
}
