//! Versioned local backup/restore, history retention, HTTPS-only WebDAV sync, and log file export.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const MAX_BACKUP_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_BACKUP_HISTORY: usize = 20;
const WEBDAV_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupFileEntry {
    pub filename: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupBundle {
    pub schema_version: u32,
    pub created_at: String,
    #[serde(default)]
    pub preferences: serde_json::Value,
    #[serde(default)]
    pub subscriptions: Vec<BackupFileEntry>,
    #[serde(default)]
    pub local_profiles: Vec<BackupFileEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalBackupInfo {
    pub filename: String,
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WebDavConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub username: String,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub auto_interval_hours: u32,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

impl WebDavConfig {
    pub fn is_empty(&self) -> bool {
        self.url.trim().is_empty()
            && self.username.trim().is_empty()
            && self.auto_interval_hours == 0
    }
}

pub fn validate_webdav_url(raw: &str) -> Result<Url, &'static str> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|_| "Invalid WebDAV URL")?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return Err("WebDAV requires an https:// URL");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Do not embed credentials directly in the WebDAV URL");
    }
    Ok(parsed)
}

fn utc_stamp_compact() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
    )
}

fn utc_stamp_iso() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
    )
}

pub fn safe_entry_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.starts_with('.')
        && !name.chars().any(char::is_control)
}

fn read_dir_entries(dir: &Path, extension: &str) -> Vec<BackupFileEntry> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !safe_entry_filename(name) || !name.ends_with(extension) {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&path) {
            out.push(BackupFileEntry {
                filename: name.to_owned(),
                content,
            });
        }
    }
    out.sort_by(|a, b| a.filename.cmp(&b.filename));
    out
}

pub fn build_bundle(config_dir: &Path) -> io::Result<BackupBundle> {
    let prefs_path = config_dir.join("preferences.json");
    let preferences = if prefs_path.is_file() {
        let raw = fs::read_to_string(&prefs_path)?;
        let mut parsed: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
        // Strip machine-specific absolute paths so restores work cleanly on a new machine.
        if let Some(obj) = parsed.as_object_mut() {
            obj.remove("engine");
            obj.remove("profile");
            obj.remove("profiles");
            obj.remove("profile_order");
        }
        parsed
    } else {
        serde_json::json!({})
    };
    let subscriptions = read_dir_entries(&config_dir.join("subscriptions"), ".json");
    let local_profiles = read_dir_entries(&config_dir.join("local-profiles"), ".yaml");
    Ok(BackupBundle {
        schema_version: CURRENT_SCHEMA_VERSION,
        created_at: utc_stamp_iso(),
        preferences,
        subscriptions,
        local_profiles,
    })
}

pub fn parse_and_upgrade_bundle(raw: &[u8]) -> io::Result<BackupBundle> {
    if raw.len() as u64 > MAX_BACKUP_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Backup exceeds 16 MiB size limit",
        ));
    }
    let val: serde_json::Value = serde_json::from_slice(raw)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid backup JSON"))?;
    // Support upgrading legacy raw Paw preferences.json snapshots without schema_version.
    if val.get("schema_version").is_none() && val.is_object() {
        return Ok(BackupBundle {
            schema_version: CURRENT_SCHEMA_VERSION,
            created_at: utc_stamp_iso(),
            preferences: val,
            subscriptions: Vec::new(),
            local_profiles: Vec::new(),
        });
    }
    let mut bundle: BackupBundle = serde_json::from_value(val)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid backup schema"))?;
    if bundle.schema_version == 0 || bundle.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unsupported backup schema version",
        ));
    }
    bundle.schema_version = CURRENT_SCHEMA_VERSION;
    Ok(bundle)
}

fn write_file_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Target path has no parent directory"))?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    io::Write::write_all(&mut temp, data)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

/// Atomically restore subscription JSONs and local YAML profiles from a bundle,
/// returning the paths of restored local YAML profiles.
pub fn restore_bundle_files(config_dir: &Path, bundle: &BackupBundle) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(config_dir)?;
    if !bundle.subscriptions.is_empty() {
        let sub_dir = config_dir.join("subscriptions");
        fs::create_dir_all(&sub_dir)?;
        for entry in &bundle.subscriptions {
            if safe_entry_filename(&entry.filename) && entry.filename.ends_with(".json") {
                write_file_atomic(&sub_dir.join(&entry.filename), entry.content.as_bytes())?;
            }
        }
    }
    let mut restored_local_profiles = Vec::new();
    if !bundle.local_profiles.is_empty() {
        let local_dir = config_dir.join("local-profiles");
        fs::create_dir_all(&local_dir)?;
        for entry in &bundle.local_profiles {
            if safe_entry_filename(&entry.filename) && entry.filename.ends_with(".yaml") {
                let target = local_dir.join(&entry.filename);
                write_file_atomic(&target, entry.content.as_bytes())?;
                restored_local_profiles.push(target);
            }
        }
    }
    Ok(restored_local_profiles)
}

pub fn read_local_backup(config_dir: &Path, filename: &str) -> io::Result<BackupBundle> {
    if !safe_entry_filename(filename) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid backup filename",
        ));
    }
    let path = backups_dir(config_dir).join(filename);
    let mut raw = Vec::new();
    fs::File::open(path)?
        .take(MAX_BACKUP_BYTES + 1)
        .read_to_end(&mut raw)?;
    parse_and_upgrade_bundle(&raw)
}

pub fn restore_bundle(config_dir: &Path, bundle: &BackupBundle) -> io::Result<()> {
    fs::create_dir_all(config_dir)?;
    let restored_locals = restore_bundle_files(config_dir, bundle)?;
    if let Some(incoming) = bundle.preferences.as_object() {
        let prefs_path = config_dir.join("preferences.json");
        let mut merged = if prefs_path.is_file() {
            fs::read_to_string(&prefs_path)
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default()
        } else {
            serde_json::Map::new()
        };
        for (k, v) in incoming {
            if matches!(
                k.as_str(),
                "engine" | "profile" | "profiles" | "profile_order"
            ) {
                continue;
            }
            merged.insert(k.clone(), v.clone());
        }
        if !restored_locals.is_empty() {
            let mut profiles = merged
                .get("profiles")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default();
            for path in restored_locals {
                if let Ok(abs) = std::path::absolute(&path) {
                    let s = serde_json::Value::String(abs.to_string_lossy().into_owned());
                    if !profiles.contains(&s) {
                        profiles.push(s);
                    }
                }
            }
            merged.insert("profiles".into(), serde_json::Value::Array(profiles));
        }
        let mut encoded = serde_json::to_vec_pretty(&serde_json::Value::Object(merged))
            .map_err(io::Error::other)?;
        encoded.push(b'\n');
        write_file_atomic(&prefs_path, &encoded)?;
    }
    Ok(())
}

pub fn backups_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("backups")
}

pub fn create_local_backup(config_dir: &Path) -> io::Result<LocalBackupInfo> {
    let dir = backups_dir(config_dir);
    fs::create_dir_all(&dir)?;
    let bundle = build_bundle(config_dir)?;
    let payload = serde_json::to_vec_pretty(&bundle).map_err(io::Error::other)?;
    let filename = format!("paw-backup-{}.json", utc_stamp_compact());
    let path = dir.join(&filename);
    fs::write(&path, &payload)?;
    prune_backup_history(&dir);
    Ok(LocalBackupInfo {
        filename,
        path,
        bytes: payload.len() as u64,
    })
}

pub fn list_local_backups(config_dir: &Path) -> Vec<LocalBackupInfo> {
    let dir = backups_dir(config_dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !safe_entry_filename(name) || !name.ends_with(".json") {
            continue;
        }
        let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        items.push(LocalBackupInfo {
            filename: name.to_owned(),
            path,
            bytes,
        });
    }
    items.sort_by(|a, b| b.filename.cmp(&a.filename));
    items
}

pub fn delete_local_backup(config_dir: &Path, filename: &str) -> io::Result<()> {
    if !safe_entry_filename(filename) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid backup filename",
        ));
    }
    fs::remove_file(backups_dir(config_dir).join(filename))
}

pub fn restore_local_backup(config_dir: &Path, filename: &str) -> io::Result<BackupBundle> {
    if !safe_entry_filename(filename) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid backup filename",
        ));
    }
    let path = backups_dir(config_dir).join(filename);
    let mut raw = Vec::new();
    fs::File::open(path)?
        .take(MAX_BACKUP_BYTES + 1)
        .read_to_end(&mut raw)?;
    let bundle = parse_and_upgrade_bundle(&raw)?;
    restore_bundle(config_dir, &bundle)?;
    Ok(bundle)
}

fn prune_backup_history(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    while files.len() > MAX_BACKUP_HISTORY {
        if let Some(oldest) = files.first() {
            let _ = fs::remove_file(oldest);
            files.remove(0);
        } else {
            break;
        }
    }
}

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn webdav_auth_header(username: &str, password: &str) -> String {
    format!(
        "Basic {}",
        base64_encode(format!("{username}:{password}").as_bytes())
    )
}

fn webdav_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(WEBDAV_TIMEOUT))
        .build()
        .into()
}

pub fn webdav_test(url: &str, username: &str, password: &str) -> Result<(), String> {
    let parsed = validate_webdav_url(url).map_err(str::to_owned)?;
    let auth = webdav_auth_header(username, password);
    let resp = webdav_agent()
        .options(parsed.as_str())
        .header("Authorization", &auth)
        .call()
        .map_err(|_| "WebDAV connection failed".to_owned())?;
    let status = resp.status().as_u16();
    if (200..300).contains(&status) || status == 405 {
        Ok(())
    } else {
        Err(format!("WebDAV server returned HTTP {status}"))
    }
}

pub fn webdav_upload(
    url: &str,
    username: &str,
    password: &str,
    filename: &str,
    payload: &[u8],
) -> Result<(), String> {
    if !safe_entry_filename(filename) {
        return Err("Invalid backup filename".into());
    }
    let mut base = validate_webdav_url(url).map_err(str::to_owned)?;
    let base_str = base.as_str().trim_end_matches('/').to_owned();
    base = Url::parse(&format!("{base_str}/{filename}")).map_err(|_| "Invalid WebDAV path")?;
    let auth = webdav_auth_header(username, password);
    let resp = webdav_agent()
        .put(base.as_str())
        .header("Authorization", &auth)
        .header("Content-Type", "application/json")
        .send(payload)
        .map_err(|_| "WebDAV upload failed".to_owned())?;
    let status = resp.status().as_u16();
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(format!("WebDAV upload returned HTTP {status}"))
    }
}

pub fn logs_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("logs")
}

pub fn export_log_lines(config_dir: &Path, lines: &[String]) -> io::Result<PathBuf> {
    let dir = logs_dir(config_dir);
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("paw-logs-{}.log", utc_stamp_compact()));
    fs::write(&path, lines.join("\n"))?;
    Ok(path)
}

pub fn clear_log_files(config_dir: &Path) -> io::Result<usize> {
    let dir = logs_dir(config_dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(0);
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|e| e == "log") {
            let _ = fs::remove_file(path);
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_round_trip_and_legacy_upgrade() {
        let src = tempfile::tempdir().unwrap();
        fs::write(
            src.path().join("preferences.json"),
            r#"{"language":"zh-CN","theme_mode":"dark","engine":"/abs/meow"}"#,
        )
        .unwrap();
        fs::create_dir_all(src.path().join("local-profiles")).unwrap();
        fs::write(
            src.path().join("local-profiles/test.yaml"),
            "mode: rule\nrules: ['MATCH,DIRECT']\n",
        )
        .unwrap();

        let created = create_local_backup(src.path()).unwrap();
        assert!(created.path.is_file());
        let listed = list_local_backups(src.path());
        assert_eq!(listed.len(), 1);

        let dst = tempfile::tempdir().unwrap();
        let raw = fs::read(&created.path).unwrap();
        let bundle = parse_and_upgrade_bundle(&raw).unwrap();
        assert_eq!(bundle.schema_version, CURRENT_SCHEMA_VERSION);
        assert!(bundle.preferences.get("engine").is_none());
        restore_bundle(dst.path(), &bundle).unwrap();
        assert!(dst.path().join("preferences.json").is_file());
        assert!(dst.path().join("local-profiles/test.yaml").is_file());

        // Legacy raw preferences.json without schema_version upgrades cleanly.
        let legacy = br#"{"theme_mode":"dark"}"#;
        let upgraded = parse_and_upgrade_bundle(legacy).unwrap();
        assert_eq!(upgraded.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(upgraded.preferences["theme_mode"], "dark");
    }

    #[test]
    fn rejects_insecure_webdav_urls_and_encodes_base64() {
        assert!(validate_webdav_url("http://dav.example.test/paw").is_err());
        assert!(validate_webdav_url("https://user:pass@dav.example.test/paw").is_err());
        assert!(validate_webdav_url("https://dav.example.test/paw").is_ok());
        assert_eq!(base64_encode(b"meow:paw"), "bWVvdzpwYXc=");
    }
}
