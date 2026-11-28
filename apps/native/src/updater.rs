//! GitHub Releases update check. The main process writes lastUpdateCheck itself.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const OWNER: &str = "vladgorbachov";
const REPO: &str = "dp-days-counter";
const USER_AGENT: &str = "dp-days-counter/2.1.1";

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub status: UpdateStatus,
    pub latest: Option<String>,
    pub html_url: Option<String>,
    pub download_url: Option<String>,
    pub sha256: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStatus {
    Available,
    NotAvailable,
    Error,
}

#[derive(Deserialize)]
struct LatestJson {
    version: Option<String>,
    url: Option<String>,
    sha256: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: Option<String>,
    browser_download_url: Option<String>,
}

pub fn check_for_updates() -> CheckResult {
    match check_inner() {
        Ok(r) => r,
        Err(message) => CheckResult {
            status: UpdateStatus::Error,
            latest: None,
            html_url: None,
            download_url: None,
            sha256: None,
            message,
        },
    }
}

fn check_inner() -> Result<CheckResult, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(12))
        .build();

    if let Ok(r) = check_latest_json(&agent) {
        return Ok(r);
    }
    check_github_api(&agent)
}

fn check_latest_json(agent: &ureq::Agent) -> Result<CheckResult, String> {
    let url = format!("https://github.com/{OWNER}/{REPO}/releases/latest/download/latest.json");
    let body = agent
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("latest.json: {e}"))?
        .into_string()
        .map_err(|e| format!("latest.json body: {e}"))?;
    let parsed: LatestJson =
        serde_json::from_str(&body).map_err(|e| format!("latest.json parse: {e}"))?;
    let latest = parsed
        .version
        .ok_or_else(|| "latest.json missing version".to_string())?;
    Ok(compare(
        &latest,
        parsed.url.as_deref(),
        parsed.url.as_deref(),
        parsed.sha256.as_deref(),
    ))
}

fn check_github_api(agent: &ureq::Agent) -> Result<CheckResult, String> {
    let url = format!("https://api.github.com/repos/{OWNER}/{REPO}/releases/latest");
    let body = agent
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| sanitize_http_error(&e))?
        .into_string()
        .map_err(|e| format!("GitHub API body: {e}"))?;
    let parsed: GithubRelease =
        serde_json::from_str(&body).map_err(|e| format!("GitHub API parse: {e}"))?;
    let tag = parsed
        .tag_name
        .ok_or_else(|| "release missing tag_name".to_string())?;
    let latest = tag.trim_start_matches('v').to_string();
    let exe = parsed.assets.iter().find_map(|asset| {
        let name = asset.name.as_deref().unwrap_or("");
        if name.ends_with(".exe") {
            asset.browser_download_url.clone()
        } else {
            None
        }
    });
    Ok(compare(
        &latest,
        parsed.html_url.as_deref(),
        exe.as_deref(),
        None,
    ))
}

fn compare(
    latest: &str,
    html_url: Option<&str>,
    download_url: Option<&str>,
    sha256: Option<&str>,
) -> CheckResult {
    let html_url = html_url
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://github.com/{OWNER}/{REPO}/releases/latest"));
    if version_newer(latest, APP_VERSION) {
        CheckResult {
            status: UpdateStatus::Available,
            latest: Some(latest.to_string()),
            html_url: Some(html_url.clone()),
            download_url: download_url.map(str::to_string).or(Some(html_url)),
            sha256: sha256.map(str::to_string),
            message: format!("Version {latest} is available."),
        }
    } else {
        CheckResult {
            status: UpdateStatus::NotAvailable,
            latest: Some(latest.to_string()),
            html_url: Some(html_url),
            download_url: None,
            sha256: None,
            message: format!("You are on the latest version (v{latest})."),
        }
    }
}

fn version_newer(remote: &str, local: &str) -> bool {
    parse_semver(remote) > parse_semver(local)
}

fn parse_semver(v: &str) -> (u64, u64, u64) {
    let v = v.trim().trim_start_matches('v');
    let mut parts = v.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| {
            s.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok()
        })
        .unwrap_or(0);
    (major, minor, patch)
}

fn sanitize_http_error(err: &ureq::Error) -> String {
    let raw = err.to_string();
    if raw.contains("404") || raw.to_lowercase().contains("not found") {
        return "No published update was found.".into();
    }
    if raw.contains("ENOTFOUND") || raw.contains("timed out") || raw.contains("Dns") {
        return "Could not reach GitHub. Check your internet connection.".into();
    }
    if raw.len() > 160 {
        format!("{}...", raw.chars().take(157).collect::<String>())
    } else {
        raw
    }
}

pub fn is_installer_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.ends_with(".exe") || lower.contains("setup") && lower.contains(".exe")
}

pub fn open_release(url: &str) -> Result<(), String> {
    open::that(url).map_err(|e| format!("open browser: {e}"))
}

pub fn download_installer(url: &str, expected_sha256: Option<&str>) -> Result<PathBuf, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build();
    let mut reader = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| sanitize_http_error(&e))?
        .into_reader();
    let mut bytes = Vec::new();
    std::io::copy(&mut reader, &mut bytes).map_err(|e| format!("download: {e}"))?;
    if let Some(expected) = expected_sha256 {
        let got = hex_sha256(&bytes);
        if !got.eq_ignore_ascii_case(expected.trim()) {
            return Err("Installer checksum did not match latest.json.".into());
        }
    }
    let dest = std::env::temp_dir().join("DP-Days-Counter-Setup.exe");
    fs::write(&dest, bytes).map_err(|e| format!("write installer: {e}"))?;
    Ok(dest)
}

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn run_installer(path: &Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("The NSIS installer runs on Windows. Opening the downloaded file is skipped here.".into());
    }
    std::process::Command::new(path)
        .spawn()
        .map_err(|e| format!("launch installer: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_compares() {
        assert!(version_newer("2.1.0", "2.0.0"));
        assert!(!version_newer("2.1.0", "2.1.0"));
        assert!(!version_newer("2.0.9", "2.1.0"));
        assert!(version_newer("v2.1.1", "2.1.0"));
    }

    #[test]
    fn installer_url_detect() {
        assert!(is_installer_url(
            "https://github.com/vladgorbachov/dp-days-counter/releases/download/v2.1.0/DP-Days-Counter-Setup-2.1.0.exe"
        ));
        assert!(!is_installer_url(
            "https://github.com/vladgorbachov/dp-days-counter/releases/latest"
        ));
    }
}
