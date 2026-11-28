//! JSON persistence compatible with the Electron app's userData files.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_DP_HOURS_PER_DAY: i32 = 24;
pub const MIN_DP_HOURS_FOR_DAY: i32 = 2;

pub type DpDays = BTreeMap<String, i32>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_update_check: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_update_check: Option<bool>,
    /// Saved contract periods (the logbook list): [start, end] as YYYY-MM-DD.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub periods: Vec<[String; 2]>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            last_update_check: None,
            auto_update_check: None,
            periods: Vec::new(),
        }
    }
}

pub struct Paths {
    #[allow(dead_code)]
    pub dir: PathBuf,
    pub dp_days: PathBuf,
    pub settings: PathBuf,
}

/// Match Electron `app.getPath('userData')` for package name `dp-days-counter`.
pub fn user_data_paths() -> Result<Paths, String> {
    let dirs = directories::ProjectDirs::from("", "", "dp-days-counter")
        .ok_or_else(|| "Could not resolve user data directory".to_string())?;
    let default_dir = dirs.config_dir().to_path_buf();
    // `directories` puts Windows data in %APPDATA%\dp-days-counter\config, but the Electron
    // app (and the docs) use %APPDATA%\dp-days-counter itself. Use that so the old journal is found.
    let dir = match std::env::var_os("APPDATA") {
        Some(appdata) if cfg!(windows) => PathBuf::from(appdata).join("dp-days-counter"),
        _ => default_dir.clone(),
    };
    fs::create_dir_all(&dir).map_err(|e| format!("create userData: {e}"))?;
    // Files an earlier native build wrote into the `config` subfolder: copy them over once.
    if dir != default_dir {
        for name in ["dp_days.json", "settings.json"] {
            let target = dir.join(name);
            let old = default_dir.join(name);
            if !target.exists() && old.exists() {
                let _ = fs::copy(&old, &target);
            }
        }
    }
    Ok(Paths {
        dp_days: dir.join("dp_days.json"),
        settings: dir.join("settings.json"),
        dir,
    })
}

fn is_valid_date_key(key: &str) -> bool {
    chrono::NaiveDate::parse_from_str(key, "%Y-%m-%d").is_ok()
}

fn hours_from_value(raw: &Value) -> Option<i32> {
    let n = if let Some(i) = raw.as_i64() {
        i
    } else if let Some(u) = raw.as_u64() {
        i64::try_from(u).ok()?
    } else if let Some(f) = raw.as_f64() {
        if f.fract() != 0.0 {
            return None;
        }
        f as i64
    } else {
        return None;
    };
    if n >= 0 && n <= i64::from(MAX_DP_HOURS_PER_DAY) {
        Some(n as i32)
    } else {
        None
    }
}

/// Drop invalid keys instead of discarding the whole file. Skip zeros.
/// Preserves legacy 1-hour days so upgrades never wipe history.
pub fn sanitize_dp_days(value: &Value) -> DpDays {
    let mut out = BTreeMap::new();
    let Some(obj) = value.as_object() else {
        return out;
    };
    for (key, raw) in obj {
        if !is_valid_date_key(key) {
            continue;
        }
        let Some(hours) = hours_from_value(raw) else {
            continue;
        };
        if hours == 0 {
            continue;
        }
        out.insert(key.clone(), hours);
    }
    out
}

fn is_fully_valid_dp_days(value: &Value) -> bool {
    let Some(obj) = value.as_object() else {
        return false;
    };
    obj.iter()
        .all(|(k, v)| is_valid_date_key(k) && hours_from_value(v).is_some())
}

pub fn load_dp_days(path: &Path) -> Result<DpDays, String> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("read dp_days.json: {e}"))?;
    let parsed: Value =
        serde_json::from_str(&raw).map_err(|e| format!("parse dp_days.json: {e}"))?;
    if parsed.as_object().is_none() {
        return Ok(BTreeMap::new());
    }
    let sanitized = sanitize_dp_days(&parsed);
    if !is_fully_valid_dp_days(&parsed) {
        let _ = write_json(path, &sanitized);
    }
    Ok(sanitized)
}

pub fn save_dp_days(path: &Path, days: &DpDays) -> Result<(), String> {
    write_json(path, days)
}

pub fn load_settings(path: &Path) -> AppSettings {
    if !path.exists() {
        return AppSettings::default();
    }
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    let Ok(value) = serde_json::from_str::<Value>(&raw) else {
        return AppSettings::default();
    };
    parse_settings(&value).unwrap_or_default()
}

pub fn save_settings(path: &Path, settings: &AppSettings) -> Result<(), String> {
    write_json(path, settings)
}

fn parse_settings(value: &Value) -> Option<AppSettings> {
    let obj = value.as_object()?;
    let theme = obj.get("theme")?.as_str()?;
    if theme != "light" && theme != "dark" {
        return None;
    }
    let last_update_check = match obj.get("lastUpdateCheck") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return None,
    };
    let auto_update_check = match obj.get("autoUpdateCheck") {
        None => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return None,
    };
    let mut periods = Vec::new();
    if let Some(Value::Array(items)) = obj.get("periods") {
        for item in items {
            if let Some(pair) = item.as_array() {
                if let (Some(Value::String(a)), Some(Value::String(b))) = (pair.first(), pair.get(1)) {
                    periods.push([a.clone(), b.clone()]);
                }
            }
        }
    }
    Some(AppSettings {
        theme: theme.to_string(),
        last_update_check,
        auto_update_check,
        periods,
    })
}

pub fn should_auto_check(settings: &AppSettings, interval_days: i64) -> bool {
    if settings.auto_update_check == Some(false) {
        return false;
    }
    let Some(last) = settings.last_update_check.as_deref() else {
        return true;
    };
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(last) else {
        return true;
    };
    let elapsed = chrono::Utc::now().signed_duration_since(parsed.with_timezone(&chrono::Utc));
    elapsed.num_days() >= interval_days
}

fn write_json<T: Serialize>(path: &Path, data: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create parent: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(data).map_err(|e| format!("serialize: {e}"))?;
    fs::write(&tmp, body).map_err(|e| format!("write temp: {e}"))?;
    // Windows cannot always rename over an existing file; fall back to copy+remove.
    fs::rename(&tmp, path).or_else(|_| {
        fs::copy(&tmp, path)
            .map(|_| ())
            .and_then(|_| fs::remove_file(&tmp))
            .map_err(|e| format!("replace: {e}"))
    })?;
    Ok(())
}

pub fn validate_hours_input(hours: i32) -> Result<Option<i32>, String> {
    if hours < 0 || hours > MAX_DP_HOURS_PER_DAY {
        return Err("Please enter a number between 0 and 24.".into());
    }
    if hours > 0 && hours < MIN_DP_HOURS_FOR_DAY {
        return Err(format!("DP day is minimum {MIN_DP_HOURS_FOR_DAY} hours"));
    }
    if hours == 0 {
        Ok(None)
    } else {
        Ok(Some(hours))
    }
}

pub fn parse_backup(raw: &str) -> Result<(DpDays, Option<AppSettings>), String> {
    let parsed: Value = serde_json::from_str(raw).map_err(|e| format!("parse backup: {e}"))?;
    if let Some(obj) = parsed.as_object() {
        if obj.contains_key("dp_days") {
            let days = sanitize_dp_days(obj.get("dp_days").unwrap_or(&Value::Null));
            let settings = obj.get("settings").and_then(parse_settings);
            return Ok((days, settings));
        }
    }
    Ok((sanitize_dp_days(&parsed), None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sanitize_drops_zeros_and_bad_keys() {
        let raw = json!({
            "2026-11-03": 12,
            "2026-11-99": 8,
            "nope": 4,
            "2026-11-04": 0,
            "2026-11-05": 1
        });
        let out = sanitize_dp_days(&raw);
        assert_eq!(out.get("2026-11-03"), Some(&12));
        assert_eq!(out.get("2026-11-05"), Some(&1));
        assert!(!out.contains_key("2026-11-04"));
        assert!(!out.contains_key("2026-11-99"));
        assert!(!out.contains_key("nope"));
    }

    #[test]
    fn backup_bundle_roundtrip() {
        let raw = r#"{"dp_days":{"2026-11-03":12},"settings":{"theme":"dark","autoUpdateCheck":true}}"#;
        let (days, settings) = parse_backup(raw).unwrap();
        assert_eq!(days.get("2026-11-03"), Some(&12));
        let settings = settings.expect("settings");
        assert_eq!(settings.theme, "dark");
        assert_eq!(settings.auto_update_check, Some(true));
    }

    #[test]
    fn hours_rules() {
        assert!(validate_hours_input(1).is_err());
        assert_eq!(validate_hours_input(0).unwrap(), None);
        assert_eq!(validate_hours_input(12).unwrap(), Some(12));
        assert!(validate_hours_input(25).is_err());
    }
}
