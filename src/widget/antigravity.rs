use crate::quota::{self, Snapshot};
use serde_json::Value;
use std::{fs, path::PathBuf};

/// Reads a quota snapshot exported or cached by Antigravity.
/// Antigravity keeps its authenticated API state in Chromium storage, so this
/// deliberately accepts only ordinary JSON cache files and never interprets
/// browser databases or credentials.
pub fn read() -> Result<Snapshot, &'static str> {
    let appdata = std::env::var_os("APPDATA").ok_or("未找到 Antigravity 数据目录")?;
    let roots = [PathBuf::from(&appdata).join("Antigravity"), PathBuf::from(appdata).join("Antigravity IDE")];
    for root in roots {
        if let Some(snapshot) = find_snapshot(&root) {
            return snapshot;
        }
    }
    Err("Antigravity 额度数据尚未找到")
}

fn find_snapshot(root: &PathBuf) -> Option<Result<Snapshot, &'static str>> {
    let candidates = [root.join("app_storage.json"), root.join("User").join("globalStorage").join("storage.json")];
    for path in candidates {
        let Ok(meta) = fs::metadata(&path) else { continue; };
        if meta.len() > 1024 * 1024 { continue; }
        let Ok(bytes) = fs::read(path) else { continue; };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else { continue; };
        let text = value.to_string();
        if text.contains("rate_limit") {
            if let Ok(snapshot) = quota::parse(&text) {
                if snapshot.five_hour.is_some() || snapshot.weekly.is_some() { return Some(Ok(snapshot)); }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_codex_compatible_cached_snapshot() {
        let root = std::env::temp_dir().join("codex-quota-widget-antigravity-test");
        let _ = fs::create_dir_all(&root);
        let path = root.join("app_storage.json");
        fs::write(&path, r#"{"rate_limit":{"primary_window":{"used_percent":25,"reset_at":1}}}"#).unwrap();
        let result = find_snapshot(&root).unwrap().unwrap();
        assert_eq!(result.five_hour.unwrap().remaining, 75);
        let _ = fs::remove_file(path);
        let _ = fs::remove_dir(root);
    }
}
