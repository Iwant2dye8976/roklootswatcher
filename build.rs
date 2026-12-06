fn main() {
    println!("cargo:rerun-if-env-changed=ROK_SUPABASE_URL");
    println!("cargo:rerun-if-env-changed=ROK_SUPABASE_ANON_KEY");
    println!("cargo:rerun-if-changed=.env");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");

    if let Ok(content) = std::fs::read_to_string(".env") {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim().trim_matches('"').trim_matches('\'');
                if key == "ROK_SUPABASE_URL" || key == "ROK_SUPABASE_ANON_KEY" {
                    println!("cargo:rustc-env={}={}", key, val);
                }
            }
        }
    }

    tauri_build::build();
}
