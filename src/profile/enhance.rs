//! Validated YAML merge and custom rule enhancement pipeline with redacted previews.
use super::{Profile, ProfileError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const MAX_MERGE_BYTES: usize = 256 * 1024;
pub const MAX_CUSTOM_RULES: usize = 512;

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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profile_merges: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_rules: Vec<CustomRule>,
}

impl EnhanceConfig {
    pub fn is_empty(&self) -> bool {
        self.global_merge.trim().is_empty()
            && self.profile_merges.values().all(|v| v.trim().is_empty())
            && self.custom_rules.is_empty()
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
            || profile_key.is_some_and(|k| !self.profile_merge(k).trim().is_empty())
            || self.custom_rules.iter().any(|r| r.enabled)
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
            | "uuid"
            | "secret"
            | "token"
            | "auth"
            | "auth-str"
            | "private-key"
            | "preshared-key"
            | "short-id"
            | "public-key"
            | "username"
            | "obfs-password"
    ) || lower.contains("password")
        || lower.contains("secret")
        || lower.contains("token")
}

fn redact_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                if is_sensitive_key(k) {
                    out.insert(k.clone(), Value::String("<redacted>".into()));
                } else {
                    out.insert(k.clone(), redact_value(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_value).collect()),
        other => other.clone(),
    }
}

pub fn redact_yaml_preview(root: &Map<String, Value>) -> String {
    let redacted = redact_value(&Value::Object(root.clone()));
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

    // Stage 3: Visual Custom Rules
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
