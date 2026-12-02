//! Versioned local backup/restore, history retention, HTTPS-only WebDAV sync, and log file export.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub const CURRENT_SCHEMA_VERSION: u32 = 2;
pub const MAX_BACKUP_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_BACKUP_HISTORY: usize = 20;
const WEBDAV_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupFileEntry {
    pub filename: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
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
                directory: None,
            });
        }
    }
    out.sort_by(|a, b| a.filename.cmp(&b.filename));
    out
}

fn is_managed_profile_dir(name: &str) -> bool {
    name.strip_prefix("profile-").is_some_and(|suffix| {
        !suffix.is_empty()
            && suffix.len() <= 128
            && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

fn is_yaml(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
}

fn safe_profile_filename(name: &str) -> bool {
    let path = Path::new(name);
    !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
        && path.file_name().is_some_and(|file| file == name)
        && is_yaml(path)
}

fn read_local_profile_entries(
    dir: &Path,
    managed_dir: Option<&str>,
    output: &mut Vec<BackupFileEntry>,
) -> io::Result<()> {
    match fs::symlink_metadata(dir) {
        Err(err) if err.kind() == io::ErrorKind::NotFound && managed_dir.is_none() => return Ok(()),
        Err(err) => return Err(err),
        Ok(meta) if !meta.is_dir() => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected a local profiles directory",
            ));
        }
        Ok(_) => {}
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        let name = entry.file_name();
        if managed_dir.is_none()
            && kind.is_dir()
            && let Some(name) = name.to_str().filter(|name| is_managed_profile_dir(name))
        {
            read_local_profile_entries(&path, Some(name), output)?;
        } else if kind.is_file() && is_yaml(&path) {
            let filename = name
                .into_string()
                .ok()
                .filter(|name| safe_profile_filename(name))
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Invalid local profile filename for backup",
                    )
                })?;
            output.push(BackupFileEntry {
                filename,
                content: fs::read_to_string(&path)?,
                directory: managed_dir.map(str::to_owned),
            });
        }
    }
    Ok(())
}

pub fn build_bundle(config_dir: &Path) -> io::Result<BackupBundle> {
    let prefs_path = config_dir.join("preferences.json");
    let mut preferences: serde_json::Map<String, serde_json::Value> = match fs::read(&prefs_path) {
        Ok(raw) => serde_json::from_slice(&raw).map_err(io::Error::other)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(err) => return Err(err),
    };
    for key in ["engine", "profile", "profiles", "profile_order", "webdav"] {
        preferences.remove(key);
    }
    // Paw omits these defaults from its preferences file. Record them explicitly
    // so a new backup can restore them while older partial backups still merge.
    for key in ["language", "theme_mode"] {
        preferences.entry(key).or_insert_with(|| "system".into());
    }
    preferences
        .entry("reduce_motion")
        .or_insert_with(|| false.into());
    let subscriptions = read_dir_entries(&config_dir.join("subscriptions"), ".json");
    let mut local_profiles = Vec::new();
    read_local_profile_entries(
        &config_dir.join("local-profiles"),
        None,
        &mut local_profiles,
    )?;
    local_profiles.sort_by(|a, b| (&a.directory, &a.filename).cmp(&(&b.directory, &b.filename)));
    Ok(BackupBundle {
        schema_version: CURRENT_SCHEMA_VERSION,
        created_at: utc_stamp_iso(),
        preferences: serde_json::Value::Object(preferences),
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
    if bundle.schema_version == 1 {
        for entry in &mut bundle.local_profiles {
            entry.directory = None;
        }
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

/// A validated set of restore destinations. Preparing it does not write to disk.
pub struct RestorePlan<'a> {
    config_dir: &'a Path,
    files: Vec<(PathBuf, &'a [u8])>,
    subscriptions: bool,
    local_profiles: Vec<PathBuf>,
}

impl<'a> RestorePlan<'a> {
    pub fn prepare(config_dir: &'a Path, bundle: &'a BackupBundle) -> io::Result<Self> {
        if !bundle.preferences.is_object() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected backup preferences to be a JSON object",
            ));
        }
        let mut plan = Self {
            config_dir,
            files: Vec::new(),
            subscriptions: !bundle.subscriptions.is_empty(),
            local_profiles: Vec::new(),
        };
        let sub_dir = config_dir.join("subscriptions");
        for entry in &bundle.subscriptions {
            if entry.directory.is_some()
                || !safe_entry_filename(&entry.filename)
                || !entry.filename.ends_with(".json")
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid subscription filename in backup",
                ));
            }
            plan.files
                .push((sub_dir.join(&entry.filename), entry.content.as_bytes()));
        }
        let local_dir = config_dir.join("local-profiles");
        for entry in &bundle.local_profiles {
            if !safe_profile_filename(&entry.filename) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid local profile filename in backup",
                ));
            }
            let path = match &entry.directory {
                None => local_dir.join(&entry.filename),
                Some(directory) if is_managed_profile_dir(directory) => {
                    local_dir.join(directory).join(&entry.filename)
                }
                Some(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Invalid local profile directory in backup",
                    ));
                }
            };
            plan.files.push((path.clone(), entry.content.as_bytes()));
            plan.local_profiles.push(path);
        }
        let mut seen = std::collections::HashSet::new();
        for (path, _) in &plan.files {
            // Treat differently cased spellings of a filename as ambiguous on
            // case-insensitive filesystems as well.
            let key = path.strip_prefix(config_dir).expect("planned restore path");
            if !seen.insert(key.to_string_lossy().to_lowercase()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Duplicate file in backup",
                ));
            }
        }
        Ok(plan)
    }

    pub fn local_profiles(&self) -> &[PathBuf] {
        &self.local_profiles
    }

    /// Publish the staged profiles, then the prepared preferences. Restore
    /// originals (or remove newly created records) if any step reports failure.
    pub fn commit(self, publish_preferences: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        fs::create_dir_all(self.config_dir)?;
        let _subscription_guard = if self.subscriptions {
            let dir = self.config_dir.join("subscriptions");
            ensure_profile_directory(&dir)?;
            Some(crate::subscription_store::SubscriptionStore::new(dir).write_guard()?)
        } else {
            None
        };
        if !self.local_profiles.is_empty() {
            let base = self.config_dir.join("local-profiles");
            ensure_profile_directory(&base)?;
            for path in &self.local_profiles {
                let parent = path.parent().expect("planned profile directory");
                if parent != base {
                    ensure_profile_directory(parent)?;
                }
            }
        }
        let staged = self
            .files
            .into_iter()
            .map(|(path, content)| StagedRestore::prepare(path, content))
            .collect::<io::Result<Vec<_>>>()?;
        let mut published = Vec::new();
        let result = (|| {
            for file in staged {
                file.replacement
                    .persist(&file.path)
                    .map_err(|err| err.error)?;
                published.push((file.path, file.original));
            }
            publish_preferences()
        })();
        if let Err(error) = result {
            let mut rollback_error = None;
            for (path, original) in published.into_iter().rev() {
                let restored = match original {
                    Some(file) => file.persist(&path).map(|_| ()).map_err(|err| {
                        let reason = err.error;
                        match err.file.keep() {
                            Ok((_, saved)) => io::Error::other(format!(
                                "{reason}. Previous file retained at {}",
                                saved.display()
                            )),
                            Err(keep_error) => io::Error::other(format!(
                                "{reason}. Could not retain previous file: {keep_error}"
                            )),
                        }
                    }),
                    None => fs::remove_file(path),
                };
                if let Err(err) = restored {
                    rollback_error.get_or_insert(err);
                }
            }
            if let Some(rollback_error) = rollback_error {
                return Err(io::Error::other(format!(
                    "{error}. Backup rollback failed: {rollback_error}"
                )));
            }
            return Err(error);
        }
        Ok(())
    }
}

struct StagedRestore {
    path: PathBuf,
    replacement: tempfile::NamedTempFile,
    original: Option<tempfile::NamedTempFile>,
}

impl StagedRestore {
    fn prepare(path: PathBuf, content: &[u8]) -> io::Result<Self> {
        let dir = path.parent().expect("planned restore directory");
        let original = match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                let mut copy = tempfile::NamedTempFile::new_in(dir)?;
                io::copy(&mut fs::File::open(&path)?, &mut copy)?;
                copy.as_file().sync_all()?;
                Some(copy)
            }
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Refusing to replace a non-file during backup restore",
                ));
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
            Err(err) => return Err(err),
        };
        let mut replacement = tempfile::NamedTempFile::new_in(dir)?;
        io::Write::write_all(&mut replacement, content)?;
        replacement.as_file().sync_all()?;
        Ok(Self {
            path,
            replacement,
            original,
        })
    }
}

fn ensure_profile_directory(path: &Path) -> io::Result<()> {
    // The parent already exists. Reject linked directories before writing YAML.
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(err)
            if err.kind() == io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(path)?.is_dir() =>
        {
            Ok(())
        }
        Err(err) => Err(err),
    }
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
    let plan = RestorePlan::prepare(config_dir, bundle)?;
    let prefs_path = config_dir.join("preferences.json");
    let mut merged = match fs::read(&prefs_path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
        Err(err) if err.kind() == io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(err) => return Err(err),
    };
    for (k, v) in bundle
        .preferences
        .as_object()
        .expect("validated backup preferences")
    {
        if matches!(
            k.as_str(),
            "engine" | "profile" | "profiles" | "profile_order" | "webdav"
        ) {
            continue;
        }
        merged.insert(k.clone(), v.clone());
    }
    if !plan.local_profiles().is_empty() {
        let mut profiles = merged
            .get("profiles")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        for path in plan.local_profiles() {
            let abs = std::path::absolute(path)?;
            let value = serde_json::Value::String(abs.to_string_lossy().into_owned());
            if !profiles.contains(&value) {
                profiles.push(value);
            }
        }
        merged.insert("profiles".into(), serde_json::Value::Array(profiles));
    }
    let mut encoded = serde_json::to_vec_pretty(&merged).map_err(io::Error::other)?;
    encoded.push(b'\n');
    plan.commit(|| write_file_atomic(&prefs_path, &encoded))
}

pub fn backups_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("backups")
}

pub fn encode_bundle(bundle: &BackupBundle) -> io::Result<Vec<u8>> {
    let payload = serde_json::to_vec_pretty(bundle).map_err(io::Error::other)?;
    if payload.len() as u64 > MAX_BACKUP_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Backup exceeds 16 MiB size limit",
        ));
    }
    Ok(payload)
}

pub fn create_local_backup(config_dir: &Path) -> io::Result<LocalBackupInfo> {
    let dir = backups_dir(config_dir);
    fs::create_dir_all(&dir)?;
    let bundle = build_bundle(config_dir)?;
    let payload = encode_bundle(&bundle)?;
    let filename = format!("paw-backup-{}.json", utc_stamp_compact());
    let path = dir.join(&filename);
    write_file_atomic(&path, &payload)?;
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

fn webdav_auth_header(username: &str, password: &str) -> Option<String> {
    if username.is_empty() && password.is_empty() {
        return None;
    }
    Some(format!(
        "Basic {}",
        base64_encode(format!("{username}:{password}").as_bytes())
    ))
}

fn webdav_base_url(raw: &str) -> Result<Url, String> {
    let mut parsed = validate_webdav_url(raw).map_err(str::to_owned)?;
    parsed.set_query(None);
    parsed.set_fragment(None);
    Ok(parsed)
}

fn webdav_join_url(raw: &str, filename: &str) -> Result<Url, String> {
    if !safe_entry_filename(filename) {
        return Err("Invalid backup filename".into());
    }
    let mut base = webdav_base_url(raw)?;
    base.path_segments_mut()
        .map_err(|_| "Invalid WebDAV path".to_owned())?
        .pop_if_empty()
        .push(filename);
    Ok(base)
}

fn webdav_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(WEBDAV_TIMEOUT))
        .build()
        .into()
}

pub fn webdav_test(url: &str, username: &str, password: &str) -> Result<(), String> {
    let parsed = webdav_base_url(url)?;
    let auth = webdav_auth_header(username, password);
    let agent = webdav_agent();
    let mut req = agent.options(parsed.as_str());
    if let Some(auth) = auth.as_deref() {
        req = req.header("Authorization", auth);
    }
    let resp = req
        .call()
        .map_err(|_| "WebDAV connection failed".to_owned())?;
    let status = resp.status().as_u16();
    if (200..300).contains(&status) || status == 207 {
        return Ok(());
    }
    if status == 405 {
        let mut pf = ureq::http::Request::builder()
            .method("PROPFIND")
            .uri(parsed.as_str())
            .header("Depth", "0");
        if let Some(auth) = auth.as_deref() {
            pf = pf.header("Authorization", auth);
        }
        let pf_req = pf
            .body(ureq::SendBody::none())
            .map_err(|_| "Invalid WebDAV request".to_owned())?;
        let pf_resp = agent
            .run(pf_req)
            .map_err(|_| "WebDAV connection failed".to_owned())?;
        let pf_status = pf_resp.status().as_u16();
        if (200..300).contains(&pf_status) || pf_status == 207 {
            return Ok(());
        }
        return Err(format!("WebDAV server returned HTTP {pf_status}"));
    }
    Err(format!("WebDAV server returned HTTP {status}"))
}

pub fn webdav_upload(
    url: &str,
    username: &str,
    password: &str,
    filename: &str,
    payload: &[u8],
) -> Result<(), String> {
    let dir_url = webdav_base_url(url)?;
    let target = webdav_join_url(url, filename)?;
    let auth = webdav_auth_header(username, password);
    let agent = webdav_agent();
    // Best-effort MKCOL so missing remote folder is created before PUT.
    if let Ok(mut builder) = ureq::http::Request::builder()
        .method("MKCOL")
        .uri(dir_url.as_str())
        .body(ureq::SendBody::none())
    {
        if let Some(auth) = auth.as_deref()
            && let Ok(val) = ureq::http::HeaderValue::from_str(auth)
        {
            builder.headers_mut().insert("Authorization", val);
        }
        let _ = agent.run(builder);
    }
    let mut req = agent
        .put(target.as_str())
        .header("Content-Type", "application/json");
    if let Some(auth) = auth.as_deref() {
        req = req.header("Authorization", auth);
    }
    let resp = req
        .send(payload)
        .map_err(|_| "WebDAV upload failed".to_owned())?;
    let status = resp.status().as_u16();
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(format!("WebDAV upload returned HTTP {status}"))
    }
}

pub fn parse_webdav_propfind_json_files(xml: &str) -> Vec<String> {
    let mut names = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(rel_start) = lower[cursor..].find("href>") {
        let content_start = cursor + rel_start + "href>".len();
        let Some(rel_end) = lower[content_start..].find("</") else {
            break;
        };
        let href = xml[content_start..content_start + rel_end].trim();
        let decoded = href.rsplit('/').next().unwrap_or("").trim();
        if safe_entry_filename(decoded)
            && decoded.ends_with(".json")
            && !names.iter().any(|n| n == decoded)
        {
            names.push(decoded.to_owned());
        }
        cursor = content_start + rel_end + 2;
    }
    names.sort_by(|a, b| b.cmp(a));
    names
}

pub fn webdav_list_backups(
    url: &str,
    username: &str,
    password: &str,
) -> Result<Vec<String>, String> {
    let parsed = webdav_base_url(url)?;
    let auth = webdav_auth_header(username, password);
    let agent = webdav_agent();
    let mut pf = ureq::http::Request::builder()
        .method("PROPFIND")
        .uri(parsed.as_str())
        .header("Depth", "1");
    if let Some(auth) = auth.as_deref() {
        pf = pf.header("Authorization", auth);
    }
    let pf_req = pf
        .body(ureq::SendBody::none())
        .map_err(|_| "Invalid WebDAV request".to_owned())?;
    let mut resp = agent
        .run(pf_req)
        .map_err(|_| "WebDAV list failed".to_owned())?;
    let status = resp.status().as_u16();
    if !((200..300).contains(&status) || status == 207) {
        return Err(format!("WebDAV PROPFIND returned HTTP {status}"));
    }
    let mut raw = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(512 * 1024)
        .read_to_end(&mut raw)
        .map_err(|_| "Failed to read WebDAV listing".to_owned())?;
    let text = String::from_utf8_lossy(&raw);
    Ok(parse_webdav_propfind_json_files(&text))
}

pub fn webdav_download(
    url: &str,
    username: &str,
    password: &str,
    filename: &str,
) -> Result<BackupBundle, String> {
    let target = webdav_join_url(url, filename)?;
    let auth = webdav_auth_header(username, password);
    let agent = webdav_agent();
    let mut req = agent.get(target.as_str());
    if let Some(auth) = auth.as_deref() {
        req = req.header("Authorization", auth);
    }
    let mut resp = req
        .call()
        .map_err(|_| "WebDAV download failed".to_owned())?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("WebDAV download returned HTTP {status}"));
    }
    let mut raw = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(MAX_BACKUP_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "Failed to read remote backup".to_owned())?;
    parse_and_upgrade_bundle(&raw).map_err(|e| e.to_string())
}

pub fn webdav_delete(
    url: &str,
    username: &str,
    password: &str,
    filename: &str,
) -> Result<(), String> {
    let target = webdav_join_url(url, filename)?;
    let auth = webdav_auth_header(username, password);
    let agent = webdav_agent();
    let mut req = agent.delete(target.as_str());
    if let Some(auth) = auth.as_deref() {
        req = req.header("Authorization", auth);
    }
    let resp = req.call().map_err(|_| "WebDAV delete failed".to_owned())?;
    let status = resp.status().as_u16();
    if (200..300).contains(&status) || status == 204 {
        Ok(())
    } else {
        Err(format!("WebDAV delete returned HTTP {status}"))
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
    fn backup_round_trip_preserves_same_name_managed_imports() {
        use crate::profile::local_import::stage_yaml;

        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        let imports = src.path().join("local-profiles");
        let mut expected = Vec::new();
        for (folder, mode) in [("first", "rule"), ("second", "direct")] {
            let source = src.path().join(folder);
            fs::create_dir(&source).unwrap();
            let file = source.join("same name.YmL");
            let yaml = format!("mode: {mode}\n");
            fs::write(&file, &yaml).unwrap();
            let staged = stage_yaml(&file, &imports).unwrap();
            let relative = staged.path().strip_prefix(src.path()).unwrap().to_owned();
            staged.keep();
            expected.push((relative, yaml));
        }

        let backup = create_local_backup(src.path()).unwrap();
        let bundle = read_local_backup(src.path(), &backup.filename).unwrap();
        assert_eq!(bundle.local_profiles.len(), 2);
        restore_bundle(dst.path(), &bundle).unwrap();

        let preferences: serde_json::Value =
            serde_json::from_slice(&fs::read(dst.path().join("preferences.json")).unwrap())
                .unwrap();
        let paths = preferences["profiles"].as_array().unwrap();
        assert_eq!(paths.len(), 2);
        for (relative, yaml) in expected {
            let path = dst.path().join(relative);
            assert_eq!(fs::read_to_string(&path).unwrap(), yaml);
            assert!(paths.iter().any(|value| value.as_str() == path.to_str()));
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(backup.path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
    }

    #[test]
    fn failed_preference_publish_rolls_back_replaced_and_new_files() {
        let dir = tempfile::tempdir().unwrap();
        let sub_dir = dir.path().join("subscriptions");
        fs::create_dir(&sub_dir).unwrap();
        let existing = sub_dir.join("old.json");
        fs::write(&existing, "previous record").unwrap();
        let mut bundle = build_bundle(dir.path()).unwrap();
        bundle.subscriptions[0].content = "restored record".into();
        bundle.subscriptions.push(BackupFileEntry {
            filename: "new.json".into(),
            content: "new record".into(),
            directory: None,
        });

        let plan = RestorePlan::prepare(dir.path(), &bundle).unwrap();
        let err = plan
            .commit(|| {
                assert_eq!(fs::read_to_string(&existing).unwrap(), "restored record");
                assert!(sub_dir.join("new.json").exists());
                Err(io::Error::other("fixture preference save failed"))
            })
            .unwrap_err();
        assert_eq!(err.to_string(), "fixture preference save failed");
        assert_eq!(fs::read_to_string(existing).unwrap(), "previous record");
        assert!(!sub_dir.join("new.json").exists());
    }

    #[test]
    fn reads_flat_profile_entries_from_version_one_backups() {
        let bundle = parse_and_upgrade_bundle(
            br#"{"schema_version":1,"created_at":"fixture","preferences":{},
                "local_profiles":[{"filename":"old.yaml","content":"mode: rule"}]}"#,
        )
        .unwrap();
        let dst = tempfile::tempdir().unwrap();
        restore_bundle(dst.path(), &bundle).unwrap();
        assert_eq!(
            fs::read_to_string(dst.path().join("local-profiles/old.yaml")).unwrap(),
            "mode: rule",
        );
    }

    #[test]
    fn rejects_insecure_webdav_urls_and_encodes_base64() {
        assert!(validate_webdav_url("http://dav.example.test/paw").is_err());
        assert!(validate_webdav_url("https://user:pass@dav.example.test/paw").is_err());
        assert!(validate_webdav_url("https://dav.example.test/paw").is_ok());
        assert_eq!(base64_encode(b"meow:paw"), "bWVvdzpwYXc=");
    }
}
