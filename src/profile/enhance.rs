//! Validated YAML merge and custom rule enhancement pipeline with redacted previews.
use super::{Profile, ProfileError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const MAX_MERGE_BYTES: usize = 256 * 1024;
pub const MAX_CUSTOM_RULES: usize = 512;
pub const MAX_CUSTOM_PROXIES: usize = 128;
pub const MAX_CUSTOM_GROUPS: usize = 64;
pub const MAX_CHAIN_HOPS: usize = 8;
pub const MAX_SCRIPT_OPS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupKind {
    #[default]
    Select,
    UrlTest,
    Fallback,
    LoadBalance,
}

impl GroupKind {
    pub const ALL: [Self; 4] = [
        Self::Select,
        Self::UrlTest,
        Self::Fallback,
        Self::LoadBalance,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::UrlTest => "url-test",
            Self::Fallback => "fallback",
            Self::LoadBalance => "load-balance",
        }
    }

    pub fn needs_probe_url(self) -> bool {
        !matches!(self, Self::Select)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomProxy {
    pub name: String,
    pub yaml: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomGroup {
    pub name: String,
    #[serde(default)]
    pub kind: GroupKind,
    #[serde(default)]
    pub proxies: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<u32>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProxyChain {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hops: Vec<String>,
}

impl ProxyChain {
    pub fn is_empty(&self) -> bool {
        !self.enabled && self.hops.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING-KEBAB-CASE")]
pub enum RuleKind {
    Domain,
    DomainSuffix,
    DomainKeyword,
    IpCidr,
    IpCidr6,
    ProcessName,
    Geoip,
    SrcIpCidr,
    DstPort,
}

impl RuleKind {
    pub const ALL: [Self; 9] = [
        Self::Domain,
        Self::DomainSuffix,
        Self::DomainKeyword,
        Self::IpCidr,
        Self::IpCidr6,
        Self::ProcessName,
        Self::Geoip,
        Self::SrcIpCidr,
        Self::DstPort,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Domain => "DOMAIN",
            Self::DomainSuffix => "DOMAIN-SUFFIX",
            Self::DomainKeyword => "DOMAIN-KEYWORD",
            Self::IpCidr => "IP-CIDR",
            Self::IpCidr6 => "IP-CIDR6",
            Self::ProcessName => "PROCESS-NAME",
            Self::Geoip => "GEOIP",
            Self::SrcIpCidr => "SRC-IP-CIDR",
            Self::DstPort => "DST-PORT",
        }
    }

    pub fn supports_no_resolve(self) -> bool {
        matches!(
            self,
            Self::IpCidr | Self::IpCidr6 | Self::Geoip | Self::SrcIpCidr
        )
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRule {
    pub kind: RuleKind,
    pub payload: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_resolve: bool,
    #[serde(default = "default_true")]
    pub prepend: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl CustomRule {
    pub fn format_rule(&self) -> Option<String> {
        let payload = self.payload.trim();
        let target = self.target.trim();
        if payload.is_empty()
            || target.is_empty()
            || payload.contains(',')
            || target.contains(',')
            || payload.chars().any(char::is_control)
            || target.chars().any(char::is_control)
        {
            return None;
        }
        let mut line = format!("{},{},{}", self.kind.as_str(), payload, target);
        if self.no_resolve && self.kind.supports_no_resolve() {
            line.push_str(",no-resolve");
        }
        Some(line)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnhanceConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub global_merge: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dns_override: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profile_merges: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_rules: Vec<CustomRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_proxies: Vec<CustomProxy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_groups: Vec<CustomGroup>,
    #[serde(default, skip_serializing_if = "ProxyChain::is_empty")]
    pub proxy_chain: ProxyChain,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub script: String,
}

impl EnhanceConfig {
    pub fn is_empty(&self) -> bool {
        self.global_merge.trim().is_empty()
            && self.dns_override.trim().is_empty()
            && self.profile_merges.values().all(|v| v.trim().is_empty())
            && self.custom_rules.is_empty()
            && self.custom_proxies.is_empty()
            && self.custom_groups.is_empty()
            && self.proxy_chain.is_empty()
            && self.script.trim().is_empty()
    }

    pub fn profile_merge(&self, profile_key: &str) -> &str {
        self.profile_merges
            .get(profile_key)
            .map_or("", String::as_str)
    }

    pub fn set_profile_merge(&mut self, profile_key: String, yaml: String) {
        if yaml.trim().is_empty() {
            self.profile_merges.remove(&profile_key);
        } else {
            self.profile_merges.insert(profile_key, yaml);
        }
    }

    pub fn has_enhancements_for(&self, profile_key: Option<&str>) -> bool {
        !self.global_merge.trim().is_empty()
            || !self.dns_override.trim().is_empty()
            || profile_key.is_some_and(|k| !self.profile_merge(k).trim().is_empty())
            || self.custom_rules.iter().any(|r| r.enabled)
            || self.custom_proxies.iter().any(|p| p.enabled)
            || self.custom_groups.iter().any(|g| g.enabled)
            || (self.proxy_chain.enabled && self.proxy_chain.hops.len() >= 2)
            || !self.script.trim().is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnhanceLogEntry {
    pub stage: &'static str,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct EnhanceReport {
    pub base_rules: usize,
    pub final_rules: usize,
    pub rules_added: usize,
    pub merged_keys: Vec<String>,
    pub log: Vec<EnhanceLogEntry>,
    pub redacted_preview: String,
}

#[derive(Clone, Debug)]
pub struct EnhanceFailure {
    pub stage: &'static str,
    pub message: String,
    pub log: Vec<EnhanceLogEntry>,
}

fn parse_merge_mapping(yaml: &str) -> Result<Map<String, Value>, &'static str> {
    if yaml.len() > MAX_MERGE_BYTES {
        return Err("Merge YAML exceeds 256 KiB limit");
    }
    let mut options = serde_saphyr::Options::default();
    options.strict_booleans = true;
    options.reject_unsupported_tags = true;
    match serde_saphyr::from_str_with_options::<Value>(yaml, options) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(Value::Null) => Ok(Map::new()),
        Ok(_) => Err("Merge YAML root must be a mapping"),
        Err(_) => Err("Invalid YAML syntax in merge document"),
    }
}

fn deep_merge(
    target: &mut Map<String, Value>,
    patch: Map<String, Value>,
    merged_keys: &mut Vec<String>,
) {
    for (key, value) in patch {
        if !merged_keys.contains(&key) {
            merged_keys.push(key.clone());
        }
        match key.as_str() {
            "prepend-rules" => prepend_array(target, "rules", value),
            "append-rules" => append_array_before_match(target, "rules", value),
            "prepend-proxies" => prepend_array(target, "proxies", value),
            "append-proxies" => append_array(target, "proxies", value),
            "prepend-proxy-groups" => prepend_array(target, "proxy-groups", value),
            "append-proxy-groups" => append_array(target, "proxy-groups", value),
            _ => match (target.get_mut(&key), value) {
                (Some(Value::Object(dst)), Value::Object(src)) => {
                    deep_merge_nested(dst, src);
                }
                (_, val) => {
                    target.insert(key, val);
                }
            },
        }
    }
}

fn deep_merge_nested(dst: &mut Map<String, Value>, src: Map<String, Value>) {
    for (k, v) in src {
        match (dst.get_mut(&k), v) {
            (Some(Value::Object(inner_dst)), Value::Object(inner_src)) => {
                deep_merge_nested(inner_dst, inner_src);
            }
            (_, val) => {
                dst.insert(k, val);
            }
        }
    }
}

fn prepend_array(target: &mut Map<String, Value>, key: &str, value: Value) {
    let Value::Array(mut items) = value else {
        return;
    };
    let existing = target
        .entry(key.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(current) = existing {
        items.append(current);
        *current = items;
    } else {
        *existing = Value::Array(items);
    }
}

fn append_array(target: &mut Map<String, Value>, key: &str, value: Value) {
    let Value::Array(mut items) = value else {
        return;
    };
    let existing = target
        .entry(key.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(current) = existing {
        current.append(&mut items);
    } else {
        *existing = Value::Array(items);
    }
}

fn append_array_before_match(target: &mut Map<String, Value>, key: &str, value: Value) {
    let Value::Array(items) = value else {
        return;
    };
    let existing = target
        .entry(key.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(current) = existing {
        let insert_at = current
            .iter()
            .position(|entry| {
                entry
                    .as_str()
                    .is_some_and(|s| s.trim_start().to_ascii_uppercase().starts_with("MATCH,"))
            })
            .unwrap_or(current.len());
        current.splice(insert_at..insert_at, items);
    } else {
        *existing = Value::Array(items);
    }
}

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "password"
            | "pass"
            | "uuid"
            | "secret"
            | "token"
            | "auth"
            | "auth-str"
            | "auth_str"
            | "authentication"
            | "private-key"
            | "private_key"
            | "preshared-key"
            | "pre-shared-key"
            | "psk"
            | "key"
            | "short-id"
            | "public-key"
            | "username"
            | "user"
            | "obfs-password"
            | "obfs_password"
            | "header"
            | "headers"
    ) || lower.contains("password")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("private-key")
        || lower.contains("private_key")
        || lower.contains("preshared")
        || lower.contains("pre-shared")
}

fn redact_provider_url(raw: &str) -> String {
    if let Ok(url) = url::Url::parse(raw)
        && let Some(host) = url.host_str()
    {
        return format!("{}://{host}/<redacted>", url.scheme());
    }
    "<redacted>".into()
}

fn redact_value(value: &Value, inside_provider: bool) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if is_sensitive_key(k) {
                    out.insert(k.clone(), Value::String("<redacted>".into()));
                } else if inside_provider && lower == "url" {
                    let redacted = v
                        .as_str()
                        .map(redact_provider_url)
                        .unwrap_or_else(|| "<redacted>".into());
                    out.insert(k.clone(), Value::String(redacted));
                } else {
                    let child_provider = inside_provider
                        || matches!(lower.as_str(), "proxy-providers" | "rule-providers");
                    out.insert(k.clone(), redact_value(v, child_provider));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| redact_value(item, inside_provider))
                .collect(),
        ),
        other => other.clone(),
    }
}

pub fn redact_yaml_preview(root: &Map<String, Value>) -> String {
    let redacted = redact_value(&Value::Object(root.clone()), false);
    serde_saphyr::to_string(&redacted).unwrap_or_else(|_| "# Preview unavailable".into())
}

pub fn apply_enhancements(
    base: &Profile,
    profile_key: Option<&str>,
    config: &EnhanceConfig,
    allow_https: bool,
) -> Result<(Profile, EnhanceReport), EnhanceFailure> {
    let mut log = Vec::new();
    let mut merged_keys = Vec::new();
    let mut root = base.root().clone();
    let base_rules = root
        .get("rules")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);

    // Stage 1: Global Merge
    if !config.global_merge.trim().is_empty() {
        match parse_merge_mapping(&config.global_merge) {
            Ok(patch) => {
                let key_count = patch.len();
                deep_merge(&mut root, patch, &mut merged_keys);
                log.push(EnhanceLogEntry {
                    stage: "Global Merge",
                    level: LogLevel::Info,
                    message: format!("Applied global merge ({key_count} top-level keys)"),
                });
            }
            Err(err) => {
                log.push(EnhanceLogEntry {
                    stage: "Global Merge",
                    level: LogLevel::Error,
                    message: err.to_owned(),
                });
                return Err(EnhanceFailure {
                    stage: "Global Merge",
                    message: err.to_owned(),
                    log,
                });
            }
        }
    }

    if !config.dns_override.trim().is_empty() {
        let dns = parse_merge_mapping(&config.dns_override).map_err(|message| EnhanceFailure {
            stage: "DNS overrides",
            message: message.to_owned(),
            log: log.clone(),
        })?;
        let patch = Map::from_iter([("dns".to_owned(), Value::Object(dns))]);
        deep_merge(&mut root, patch, &mut merged_keys);
    }

    // Stage 2: Per-Profile Merge
    if let Some(key) = profile_key {
        let yaml = config.profile_merge(key);
        if !yaml.trim().is_empty() {
            match parse_merge_mapping(yaml) {
                Ok(patch) => {
                    let key_count = patch.len();
                    deep_merge(&mut root, patch, &mut merged_keys);
                    log.push(EnhanceLogEntry {
                        stage: "Profile Merge",
                        level: LogLevel::Info,
                        message: format!("Applied profile merge ({key_count} top-level keys)"),
                    });
                }
                Err(err) => {
                    log.push(EnhanceLogEntry {
                        stage: "Profile Merge",
                        level: LogLevel::Error,
                        message: err.to_owned(),
                    });
                    return Err(EnhanceFailure {
                        stage: "Profile Merge",
                        message: err.to_owned(),
                        log,
                    });
                }
            }
        }
    }

    // Stage 3a: Custom Proxies
    let mut added_proxies = 0usize;
    for proxy in config.custom_proxies.iter().take(MAX_CUSTOM_PROXIES) {
        if !proxy.enabled {
            continue;
        }
        let name = proxy.name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            let msg = "Custom proxy name cannot be empty or contain control characters".to_owned();
            log.push(EnhanceLogEntry {
                stage: "Custom Proxies",
                level: LogLevel::Error,
                message: msg.clone(),
            });
            return Err(EnhanceFailure {
                stage: "Custom Proxies",
                message: msg,
                log,
            });
        }
        let mut node_map = parse_merge_mapping(&proxy.yaml).map_err(|err| {
            let msg = format!("Proxy '{name}': {err}");
            log.push(EnhanceLogEntry {
                stage: "Custom Proxies",
                level: LogLevel::Error,
                message: msg.clone(),
            });
            EnhanceFailure {
                stage: "Custom Proxies",
                message: msg,
                log: log.clone(),
            }
        })?;
        node_map.insert("name".into(), Value::String(name.to_owned()));
        if !node_map.contains_key("type")
            || !node_map.contains_key("server")
            || !node_map.contains_key("port")
        {
            let msg = format!("Proxy '{name}' requires type, server, and port fields");
            log.push(EnhanceLogEntry {
                stage: "Custom Proxies",
                level: LogLevel::Error,
                message: msg.clone(),
            });
            return Err(EnhanceFailure {
                stage: "Custom Proxies",
                message: msg,
                log,
            });
        }
        let list = root
            .entry("proxies".to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if !list.is_array() {
            *list = Value::Array(Vec::new());
        }
        if let Value::Array(arr) = list {
            arr.retain(|item| item.get("name").and_then(Value::as_str) != Some(name));
            arr.push(Value::Object(node_map));
            added_proxies += 1;
        }
    }
    if added_proxies > 0 {
        log.push(EnhanceLogEntry {
            stage: "Custom Proxies",
            level: LogLevel::Info,
            message: format!("Applied {added_proxies} custom proxies"),
        });
    }

    // Stage 3b: Custom Proxy Groups
    let mut added_groups = 0usize;
    for group in config.custom_groups.iter().take(MAX_CUSTOM_GROUPS) {
        if !group.enabled {
            continue;
        }
        let name = group.name.trim();
        let members: Vec<Value> = group
            .proxies
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty() && !p.chars().any(char::is_control))
            .map(|p| Value::String(p.to_owned()))
            .collect();
        if name.is_empty() || members.is_empty() {
            let msg = format!("Group '{name}' requires a name and at least one member");
            log.push(EnhanceLogEntry {
                stage: "Custom Groups",
                level: LogLevel::Error,
                message: msg.clone(),
            });
            return Err(EnhanceFailure {
                stage: "Custom Groups",
                message: msg,
                log,
            });
        }
        let mut group_map = Map::new();
        group_map.insert("name".into(), Value::String(name.to_owned()));
        group_map.insert("type".into(), Value::String(group.kind.as_str().to_owned()));
        group_map.insert("proxies".into(), Value::Array(members));
        if group.kind.needs_probe_url() {
            let url = group
                .url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .unwrap_or("https://www.gstatic.com/generate_204");
            group_map.insert("url".into(), Value::String(url.to_owned()));
            group_map.insert(
                "interval".into(),
                Value::Number(serde_json::Number::from(group.interval.unwrap_or(300))),
            );
        }
        let list = root
            .entry("proxy-groups".to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if !list.is_array() {
            *list = Value::Array(Vec::new());
        }
        if let Value::Array(arr) = list {
            arr.retain(|item| item.get("name").and_then(Value::as_str) != Some(name));
            arr.insert(0, Value::Object(group_map));
            added_groups += 1;
        }
    }
    if added_groups > 0 {
        log.push(EnhanceLogEntry {
            stage: "Custom Groups",
            level: LogLevel::Info,
            message: format!("Applied {added_groups} custom proxy groups"),
        });
    }

    // Stage 3c: Proxy Chain (sequential dialer-proxy wiring)
    if config.proxy_chain.enabled && config.proxy_chain.hops.len() >= 2 {
        let hops: Vec<&str> = config
            .proxy_chain
            .hops
            .iter()
            .take(MAX_CHAIN_HOPS)
            .map(String::as_str)
            .collect();
        let mut seen = std::collections::HashSet::new();
        for hop in &hops {
            if !seen.insert(*hop) {
                let msg = format!("Duplicate hop '{hop}' in proxy chain");
                log.push(EnhanceLogEntry {
                    stage: "Proxy Chain",
                    level: LogLevel::Error,
                    message: msg.clone(),
                });
                return Err(EnhanceFailure {
                    stage: "Proxy Chain",
                    message: msg,
                    log,
                });
            }
        }
        let proxies_arr = root
            .get_mut("proxies")
            .and_then(Value::as_array_mut)
            .ok_or_else(|| {
                let msg = "Profile defines no proxies for proxy chain".to_owned();
                log.push(EnhanceLogEntry {
                    stage: "Proxy Chain",
                    level: LogLevel::Error,
                    message: msg.clone(),
                });
                EnhanceFailure {
                    stage: "Proxy Chain",
                    message: msg,
                    log: log.clone(),
                }
            })?;
        for hop in &hops {
            let exists = proxies_arr
                .iter()
                .any(|p| p.get("name").and_then(Value::as_str) == Some(*hop));
            if !exists {
                let msg = format!("Chain hop '{hop}' not found in profile proxies");
                log.push(EnhanceLogEntry {
                    stage: "Proxy Chain",
                    level: LogLevel::Error,
                    message: msg.clone(),
                });
                return Err(EnhanceFailure {
                    stage: "Proxy Chain",
                    message: msg,
                    log,
                });
            }
        }
        for pair in hops.windows(2) {
            let (prev_hop, next_hop) = (pair[0], pair[1]);
            if let Some(node) = proxies_arr
                .iter_mut()
                .find(|p| p.get("name").and_then(Value::as_str) == Some(next_hop))
                .and_then(Value::as_object_mut)
            {
                node.insert("dialer-proxy".into(), Value::String(prev_hop.to_owned()));
            }
        }
        if let Some(exit_hop) = hops.last() {
            let mut chain_group = Map::new();
            chain_group.insert("name".into(), Value::String("Proxy Chain".into()));
            chain_group.insert("type".into(), Value::String("select".into()));
            chain_group.insert(
                "proxies".into(),
                Value::Array(vec![
                    Value::String((*exit_hop).to_owned()),
                    Value::String("DIRECT".into()),
                ]),
            );
            let groups = root
                .entry("proxy-groups".to_owned())
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(arr) = groups {
                arr.retain(|g| g.get("name").and_then(Value::as_str) != Some("Proxy Chain"));
                arr.insert(0, Value::Object(chain_group));
            }
        }
        log.push(EnhanceLogEntry {
            stage: "Proxy Chain",
            level: LogLevel::Info,
            message: format!("Wired {} hops: {}", hops.len(), hops.join(" -> ")),
        });
    }

    // Stage 3d: Visual Custom Rules
    let mut prepend_lines = Vec::new();
    let mut append_lines = Vec::new();
    let mut skipped_rules = 0usize;
    for rule in config.custom_rules.iter().take(MAX_CUSTOM_RULES) {
        if !rule.enabled {
            continue;
        }
        match rule.format_rule() {
            Some(line) if rule.prepend => prepend_lines.push(Value::String(line)),
            Some(line) => append_lines.push(Value::String(line)),
            None => skipped_rules += 1,
        }
    }
    let rules_added = prepend_lines.len() + append_lines.len();
    if !prepend_lines.is_empty() {
        prepend_array(&mut root, "rules", Value::Array(prepend_lines));
    }
    if !append_lines.is_empty() {
        append_array_before_match(&mut root, "rules", Value::Array(append_lines));
    }
    if rules_added > 0 {
        log.push(EnhanceLogEntry {
            stage: "Custom Rules",
            level: LogLevel::Info,
            message: format!("Injected {rules_added} custom rules"),
        });
    }
    if skipped_rules > 0 {
        log.push(EnhanceLogEntry {
            stage: "Custom Rules",
            level: LogLevel::Warn,
            message: format!("Skipped {skipped_rules} invalid custom rules"),
        });
    }

    // Stage 3e: Sandboxed Transform Script
    if !config.script.trim().is_empty() {
        run_transform_script(&mut root, &config.script, &mut log)?;
    }

    // Stage 4: Dry-run validation against Paw's managed security invariants
    let enhanced = Profile::from_root(root, base.cache_scope_cloned());
    if let Err(err) = enhanced.managed_with_https(
        std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 19200),
        19201,
        "validation-probe",
        allow_https,
    ) {
        let msg = match err {
            ProfileError::UnsupportedField(field) => {
                format!("Enhanced config introduced unsupported field: {field}")
            }
            other => format!("Enhanced config validation failed: {other}"),
        };
        log.push(EnhanceLogEntry {
            stage: "Validation",
            level: LogLevel::Error,
            message: msg.clone(),
        });
        return Err(EnhanceFailure {
            stage: "Validation",
            message: msg,
            log,
        });
    }

    let final_rules = enhanced
        .root()
        .get("rules")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    log.push(EnhanceLogEntry {
        stage: "Validation",
        level: LogLevel::Info,
        message: format!("Validated successfully ({final_rules} rules)"),
    });
    let redacted_preview = redact_yaml_preview(enhanced.root());
    Ok((
        enhanced,
        EnhanceReport {
            base_rules,
            final_rules,
            rules_added,
            merged_keys,
            log,
            redacted_preview,
        },
    ))
}

fn set_nested_path(root: &mut Map<String, Value>, path: &str, value: Value) -> Result<(), String> {
    let segments: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return Err("Empty path in set directive".into());
    }
    let first = segments[0];
    let first_lower = first.to_ascii_lowercase();
    if matches!(
        first_lower.as_str(),
        "listeners"
            | "subscriptions"
            | "script"
            | "post-up"
            | "post-down"
            | "external-controller"
            | "secret"
    ) {
        return Err(format!(
            "Cannot mutate restricted field '{first}' from script"
        ));
    }
    let mut current = root;
    for segment in &segments[..segments.len() - 1] {
        let entry = current
            .entry((*segment).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        current = entry
            .as_object_mut()
            .ok_or_else(|| format!("Path '{segment}' is not a mapping"))?;
    }
    current.insert(segments[segments.len() - 1].to_owned(), value);
    Ok(())
}

fn delete_nested_path(root: &mut Map<String, Value>, path: &str) {
    let segments: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return;
    }
    let mut current = root;
    for segment in &segments[..segments.len() - 1] {
        let Some(next) = current.get_mut(*segment).and_then(Value::as_object_mut) else {
            return;
        };
        current = next;
    }
    current.remove(segments[segments.len() - 1]);
}

fn run_transform_script(
    root: &mut Map<String, Value>,
    script: &str,
    log: &mut Vec<EnhanceLogEntry>,
) -> Result<(), EnhanceFailure> {
    if script.len() > MAX_MERGE_BYTES {
        let msg = "Script exceeds 256 KiB limit".to_owned();
        log.push(EnhanceLogEntry {
            stage: "Script Sandbox",
            level: LogLevel::Error,
            message: msg.clone(),
        });
        return Err(EnhanceFailure {
            stage: "Script Sandbox",
            message: msg,
            log: log.clone(),
        });
    }
    let mut executed = 0usize;
    for (line_idx, raw_line) in script.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        executed += 1;
        if executed > MAX_SCRIPT_OPS {
            let msg = format!("Script exceeded {MAX_SCRIPT_OPS} operations at line {line_no}");
            log.push(EnhanceLogEntry {
                stage: "Script Sandbox",
                level: LogLevel::Error,
                message: msg.clone(),
            });
            return Err(EnhanceFailure {
                stage: "Script Sandbox",
                message: msg,
                log: log.clone(),
            });
        }
        let fail = |msg: String, log: &mut Vec<EnhanceLogEntry>| {
            log.push(EnhanceLogEntry {
                stage: "Script Sandbox",
                level: LogLevel::Error,
                message: msg.clone(),
            });
            EnhanceFailure {
                stage: "Script Sandbox",
                message: msg,
                log: log.clone(),
            }
        };
        if let Some(rest) = line.strip_prefix("set ") {
            let Some((path, raw_val)) = rest.split_once('=') else {
                return Err(fail(
                    format!("Line {line_no}: expected 'set <path> = <json>'"),
                    log,
                ));
            };
            let parsed: Value = serde_json::from_str(raw_val.trim()).map_err(|_| {
                fail(
                    format!("Line {line_no}: invalid JSON value in set directive"),
                    log,
                )
            })?;
            set_nested_path(root, path.trim(), parsed)
                .map_err(|err| fail(format!("Line {line_no}: {err}"), log))?;
        } else if let Some(path) = line.strip_prefix("delete ") {
            delete_nested_path(root, path.trim());
        } else if let Some(rule) = line.strip_prefix("prepend_rule ") {
            let rule = rule.trim();
            if !rule.is_empty() {
                prepend_array(
                    root,
                    "rules",
                    Value::Array(vec![Value::String(rule.to_owned())]),
                );
            }
        } else if let Some(rule) = line.strip_prefix("append_rule ") {
            let rule = rule.trim();
            if !rule.is_empty() {
                append_array_before_match(
                    root,
                    "rules",
                    Value::Array(vec![Value::String(rule.to_owned())]),
                );
            }
        } else if let Some(needle) = line.strip_prefix("remove_rule ") {
            let needle = needle.trim();
            if needle.is_empty() {
                return Err(fail(
                    format!("Line {line_no}: remove_rule requires a non-empty pattern"),
                    log,
                ));
            }
            if let Some(rules) = root.get_mut("rules").and_then(Value::as_array_mut) {
                rules.retain(|item| !item.as_str().is_some_and(|s| s.contains(needle)));
            }
        } else if let Some(rest) = line.strip_prefix("rename_proxy ") {
            let Some((from, to)) = rest.split_once("=>") else {
                return Err(fail(
                    format!("Line {line_no}: expected 'rename_proxy <old> => <new>'"),
                    log,
                ));
            };
            let (from, to) = (from.trim(), to.trim());
            if from.is_empty() || to.is_empty() || to.chars().any(char::is_control) {
                return Err(fail(
                    format!("Line {line_no}: rename_proxy requires valid non-empty names"),
                    log,
                ));
            }
            if from != to
                && root
                    .get("proxies")
                    .and_then(Value::as_array)
                    .is_some_and(|proxies| {
                        proxies
                            .iter()
                            .any(|p| p.get("name").and_then(Value::as_str) == Some(to))
                    })
            {
                return Err(fail(
                    format!("Line {line_no}: proxy '{to}' already exists"),
                    log,
                ));
            }
            if let Some(proxies) = root.get_mut("proxies").and_then(Value::as_array_mut) {
                for node in proxies.iter_mut().filter_map(Value::as_object_mut) {
                    if node.get("name").and_then(Value::as_str) == Some(from) {
                        node.insert("name".into(), Value::String(to.to_owned()));
                    }
                    if node.get("dialer-proxy").and_then(Value::as_str) == Some(from) {
                        node.insert("dialer-proxy".into(), Value::String(to.to_owned()));
                    }
                }
            }
            if let Some(groups) = root.get_mut("proxy-groups").and_then(Value::as_array_mut) {
                for group in groups.iter_mut().filter_map(Value::as_object_mut) {
                    if let Some(members) = group.get_mut("proxies").and_then(Value::as_array_mut) {
                        for m in members {
                            if m.as_str() == Some(from) {
                                *m = Value::String(to.to_owned());
                            }
                        }
                    }
                }
            }
        } else if let Some(needle) = line.strip_prefix("drop_proxy ") {
            let needle = needle.trim();
            if needle.is_empty() {
                return Err(fail(
                    format!("Line {line_no}: drop_proxy requires a non-empty pattern"),
                    log,
                ));
            }
            let mut removed = Vec::new();
            if let Some(proxies) = root.get_mut("proxies").and_then(Value::as_array_mut) {
                proxies.retain(|node| {
                    let name = node.get("name").and_then(Value::as_str).unwrap_or("");
                    if name.contains(needle) {
                        removed.push(name.to_owned());
                        false
                    } else {
                        true
                    }
                });
            }
            if !removed.is_empty()
                && let Some(groups) = root.get_mut("proxy-groups").and_then(Value::as_array_mut)
            {
                for group in groups.iter_mut().filter_map(Value::as_object_mut) {
                    if let Some(members) = group.get_mut("proxies").and_then(Value::as_array_mut) {
                        members.retain(|m| {
                            m.as_str()
                                .is_none_or(|name| !removed.iter().any(|r| r == name))
                        });
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("set_dialer ") {
            let Some((node_name, via)) = rest.split_once('=') else {
                return Err(fail(
                    format!("Line {line_no}: expected 'set_dialer <node> = <via>'"),
                    log,
                ));
            };
            let (node_name, via) = (node_name.trim(), via.trim());
            if node_name.is_empty() || via.is_empty() {
                return Err(fail(
                    format!("Line {line_no}: set_dialer requires non-empty node and via names"),
                    log,
                ));
            }
            if node_name == via {
                return Err(fail(
                    format!("Line {line_no}: set_dialer cannot form a self-loop on '{node_name}'"),
                    log,
                ));
            }
            // Reject cycles in existing dialer-proxy links before mutating.
            if let Some(proxies) = root.get("proxies").and_then(Value::as_array) {
                let mut cursor = via;
                let mut visited = std::collections::HashSet::new();
                while visited.insert(cursor) {
                    if cursor == node_name {
                        return Err(fail(
                            format!(
                                "Line {line_no}: set_dialer would create a cycle through '{node_name}'"
                            ),
                            log,
                        ));
                    }
                    let Some(next) = proxies
                        .iter()
                        .find(|p| p.get("name").and_then(Value::as_str) == Some(cursor))
                        .and_then(|p| p.get("dialer-proxy"))
                        .and_then(Value::as_str)
                    else {
                        break;
                    };
                    cursor = next;
                }
            }
            if let Some(proxies) = root.get_mut("proxies").and_then(Value::as_array_mut)
                && let Some(node) = proxies
                    .iter_mut()
                    .find(|p| p.get("name").and_then(Value::as_str) == Some(node_name))
                    .and_then(Value::as_object_mut)
            {
                node.insert("dialer-proxy".into(), Value::String(via.to_owned()));
            }
        } else {
            return Err(fail(
                format!("Line {line_no}: unknown script directive '{line}'"),
                log,
            ));
        }
    }
    if executed > 0 {
        log.push(EnhanceLogEntry {
            stage: "Script Sandbox",
            level: LogLevel::Info,
            message: format!("Executed {executed} sandboxed transform directives"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_override_uses_the_existing_merge_order_and_leaves_other_fields_intact() {
        let base = Profile::parse(
            "mode: rule\ndns: {enable: false, ipv6: true}\nrules: ['MATCH,DIRECT']\n",
        )
        .unwrap();
        let mut config = EnhanceConfig {
            global_merge: "dns: {enable: false, enhanced-mode: 'fake-ip'}\n".into(),
            dns_override: "enable: true\nnameserver: ['1.1.1.1']\n".into(),
            ..Default::default()
        };
        let (result, _) = apply_enhancements(&base, Some("test"), &config, true).unwrap();
        assert_eq!(result.root()["dns"]["enable"], true);
        assert_eq!(result.root()["dns"]["ipv6"], true);
        assert_eq!(result.root()["dns"]["enhanced-mode"], "fake-ip");
        assert_eq!(result.root()["dns"]["nameserver"][0], "1.1.1.1");

        config.set_profile_merge("test".into(), "dns: {enable: false}\n".into());
        let (result, _) = apply_enhancements(&base, Some("test"), &config, true).unwrap();
        assert_eq!(result.root()["dns"]["enable"], false);
        config.dns_override = "['not a mapping']".into();
        assert!(apply_enhancements(&base, Some("test"), &config, true).is_err());
    }

    #[test]
    fn global_and_profile_merge_prepend_rules_and_redact_secrets() {
        let base = Profile::parse(
            "mode: rule\nproxies:\n  - {name: hk, type: trojan, server: hk.test, port: 443, password: super-secret}\nrules:\n  - DOMAIN,existing.test,DIRECT\n  - MATCH,PROXY\n",
        )
        .unwrap();
        let mut config = EnhanceConfig {
            global_merge:
                "dns:\n  enable: true\nprepend-rules:\n  - DOMAIN-SUFFIX,global.test,PROXY\n".into(),
            profile_merges: BTreeMap::new(),
            custom_rules: vec![
                CustomRule {
                    kind: RuleKind::Domain,
                    payload: "first.test".into(),
                    target: "DIRECT".into(),
                    no_resolve: false,
                    prepend: true,
                    enabled: true,
                },
                CustomRule {
                    kind: RuleKind::IpCidr,
                    payload: "10.0.0.0/8".into(),
                    target: "DIRECT".into(),
                    no_resolve: true,
                    prepend: false,
                    enabled: true,
                },
            ],
            ..Default::default()
        };
        config.set_profile_merge(
            "/profiles/a.yaml".into(),
            "append-rules:\n  - DOMAIN,before-match.test,REJECT\n".into(),
        );
        let (enhanced, report) =
            apply_enhancements(&base, Some("/profiles/a.yaml"), &config, true).unwrap();
        let rules: Vec<&str> = enhanced.root()["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            rules,
            vec![
                "DOMAIN,first.test,DIRECT",
                "DOMAIN-SUFFIX,global.test,PROXY",
                "DOMAIN,existing.test,DIRECT",
                "DOMAIN,before-match.test,REJECT",
                "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve",
                "MATCH,PROXY",
            ]
        );
        assert_eq!(report.base_rules, 2);
        assert_eq!(report.final_rules, 6);
        assert_eq!(report.rules_added, 2);
        assert!(!report.redacted_preview.contains("super-secret"));
        assert!(report.redacted_preview.contains("<redacted>"));
    }

    #[test]
    fn invalid_merge_or_forbidden_field_fails_with_stage_diagnostic() {
        let base = Profile::parse("mode: rule\nrules:\n  - MATCH,DIRECT\n").unwrap();
        let bad_syntax = EnhanceConfig {
            global_merge: "dns: [unterminated".into(),
            ..Default::default()
        };
        let err = apply_enhancements(&base, None, &bad_syntax, true)
            .err()
            .unwrap();
        assert_eq!(err.stage, "Global Merge");

        let forbidden = EnhanceConfig {
            global_merge: "post-up: /bin/sh\n".into(),
            ..Default::default()
        };
        let err = apply_enhancements(&base, None, &forbidden, true)
            .err()
            .unwrap();
        assert_eq!(err.stage, "Validation");
        assert!(err.message.contains("post-up"));
    }

    #[test]
    fn custom_proxies_groups_and_multi_hop_chain_wire_dialer_proxy() {
        let base = Profile::parse(
            "mode: rule\nproxies:\n  - {name: EntryHK, type: socks5, server: 1.1.1.1, port: 1080}\n  - {name: RelayJP, type: socks5, server: 2.2.2.2, port: 1080}\nrules:\n  - MATCH,DIRECT\n",
        )
        .unwrap();
        let config = EnhanceConfig {
            custom_proxies: vec![CustomProxy {
                name: "ExitUS".into(),
                yaml: "type: socks5\nserver: 3.3.3.3\nport: 1080\npassword: hidden-value\n".into(),
                enabled: true,
            }],
            custom_groups: vec![CustomGroup {
                name: "Streaming".into(),
                kind: GroupKind::UrlTest,
                proxies: vec!["ExitUS".into(), "RelayJP".into()],
                url: None,
                interval: Some(180),
                enabled: true,
            }],
            proxy_chain: ProxyChain {
                enabled: true,
                hops: vec!["EntryHK".into(), "RelayJP".into(), "ExitUS".into()],
            },
            ..Default::default()
        };
        let (enhanced, report) = apply_enhancements(&base, None, &config, true).unwrap();
        let proxies = enhanced.root()["proxies"].as_array().unwrap();
        let relay = proxies.iter().find(|p| p["name"] == "RelayJP").unwrap();
        let exit = proxies.iter().find(|p| p["name"] == "ExitUS").unwrap();
        assert_eq!(relay["dialer-proxy"], "EntryHK");
        assert_eq!(exit["dialer-proxy"], "RelayJP");
        assert!(!report.redacted_preview.contains("hidden-value"));
        let groups = enhanced.root()["proxy-groups"].as_array().unwrap();
        assert!(groups.iter().any(|g| g["name"] == "Proxy Chain"));
        assert!(groups.iter().any(|g| g["name"] == "Streaming"));

        // Missing hop must fail cleanly in the Proxy Chain stage.
        let bad_chain = EnhanceConfig {
            proxy_chain: ProxyChain {
                enabled: true,
                hops: vec!["EntryHK".into(), "MissingNode".into()],
            },
            ..Default::default()
        };
        let err = apply_enhancements(&base, None, &bad_chain, true)
            .err()
            .unwrap();
        assert_eq!(err.stage, "Proxy Chain");
        assert!(err.message.contains("MissingNode"));
    }

    #[test]
    fn sandboxed_script_transforms_safely_and_blocks_restricted_fields() {
        let base = Profile::parse(
            "mode: rule\nproxies:\n  - {name: OldHK, type: socks5, server: 1.1.1.1, port: 1080}\n  - {name: ExpireInfo, type: socks5, server: 2.2.2.2, port: 1080}\nproxy-groups:\n  - {name: Main, type: select, proxies: [OldHK, ExpireInfo]}\nrules:\n  - MATCH,Main\n",
        )
        .unwrap();
        let config = EnhanceConfig {
            script: "# comment\nset dns.enable = true\nrename_proxy OldHK => FastHK\ndrop_proxy Expire\nprepend_rule DOMAIN,script.test,DIRECT\n".into(),
            ..Default::default()
        };
        let (enhanced, _report) = apply_enhancements(&base, None, &config, true).unwrap();
        assert_eq!(enhanced.root()["dns"]["enable"], true);
        let proxies = enhanced.root()["proxies"].as_array().unwrap();
        assert_eq!(proxies.len(), 1);
        assert_eq!(proxies[0]["name"], "FastHK");
        let members = enhanced.root()["proxy-groups"][0]["proxies"]
            .as_array()
            .unwrap();
        assert_eq!(members, &vec![Value::String("FastHK".into())]);
        assert_eq!(enhanced.root()["rules"][0], "DOMAIN,script.test,DIRECT");

        let restricted = EnhanceConfig {
            script: "set post-up = \"/bin/sh\"\n".into(),
            ..Default::default()
        };
        let err = apply_enhancements(&base, None, &restricted, true)
            .err()
            .unwrap();
        assert_eq!(err.stage, "Script Sandbox");
    }
}
