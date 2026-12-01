//! Media/AI unlock checks, website latency probes, and exit IP detection over the local proxy.
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    time::{Duration, Instant},
};

const PROBE_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_BODY_BYTES: u64 = 64 * 1024;
const MAX_JSON_BYTES: u64 = 16 * 1024;
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCategory {
    Streaming,
    Ai,
    Platform,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaStatus {
    #[default]
    Pending,
    Checking,
    Unlocked,
    OriginalsOnly,
    Blocked,
    Failed,
    TimedOut,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaResult {
    pub id: String,
    pub status: MediaStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct MediaService {
    pub id: &'static str,
    pub name: &'static str,
    pub category: MediaCategory,
    pub url: &'static str,
}

pub const MEDIA_SERVICES: [MediaService; 13] = [
    MediaService {
        id: "netflix",
        name: "Netflix",
        category: MediaCategory::Streaming,
        url: "https://www.netflix.com/title/80018499",
    },
    MediaService {
        id: "youtube",
        name: "YouTube Premium",
        category: MediaCategory::Streaming,
        url: "https://www.youtube.com/premium",
    },
    MediaService {
        id: "disney",
        name: "Disney+",
        category: MediaCategory::Streaming,
        url: "https://www.disneyplus.com/",
    },
    MediaService {
        id: "prime",
        name: "Prime Video",
        category: MediaCategory::Streaming,
        url: "https://www.primevideo.com/",
    },
    MediaService {
        id: "dazn",
        name: "DAZN",
        category: MediaCategory::Streaming,
        url: "https://www.dazn.com/",
    },
    MediaService {
        id: "spotify",
        name: "Spotify",
        category: MediaCategory::Streaming,
        url: "https://open.spotify.com/",
    },
    MediaService {
        id: "bilibili",
        name: "Bilibili",
        category: MediaCategory::Streaming,
        url: "https://api.bilibili.com/pgc/player/web/playurl?avid=82846771&qn=0&type=&otype=json&ep_id=307247&fourk=1&fnver=0&fnval=16&module=bangumi",
    },
    MediaService {
        id: "tiktok",
        name: "TikTok",
        category: MediaCategory::Streaming,
        url: "https://www.tiktok.com/",
    },
    MediaService {
        id: "chatgpt",
        name: "ChatGPT / OpenAI",
        category: MediaCategory::Ai,
        url: "https://chatgpt.com/cdn-cgi/trace",
    },
    MediaService {
        id: "claude",
        name: "Claude",
        category: MediaCategory::Ai,
        url: "https://claude.ai/cdn-cgi/trace",
    },
    MediaService {
        id: "gemini",
        name: "Gemini",
        category: MediaCategory::Ai,
        url: "https://gemini.google.com/",
    },
    MediaService {
        id: "copilot",
        name: "GitHub Copilot",
        category: MediaCategory::Ai,
        url: "https://api.github.com/meta",
    },
    MediaService {
        id: "steam",
        name: "Steam Store",
        category: MediaCategory::Platform,
        url: "https://store.steampowered.com/",
    },
];

pub fn default_media_results() -> Vec<MediaResult> {
    MEDIA_SERVICES
        .iter()
        .map(|service| MediaResult {
            id: service.id.to_owned(),
            status: MediaStatus::Pending,
            region: None,
            elapsed_ms: None,
            checked_at: None,
        })
        .collect()
}

pub fn merge_saved_media_results(saved: &[MediaResult]) -> Vec<MediaResult> {
    MEDIA_SERVICES
        .iter()
        .map(|service| {
            saved
                .iter()
                .find(|entry| entry.id == service.id)
                .cloned()
                .map(|mut entry| {
                    if entry.status == MediaStatus::Checking {
                        entry.status = MediaStatus::Pending;
                    }
                    entry
                })
                .unwrap_or_else(|| MediaResult {
                    id: service.id.to_owned(),
                    status: MediaStatus::Pending,
                    region: None,
                    elapsed_ms: None,
                    checked_at: None,
                })
        })
        .collect()
}

fn utc_timestamp_now() -> String {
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

fn proxy_agent(port: u16) -> Option<ureq::Agent> {
    let proxy = ureq::Proxy::new(&format!("http://127.0.0.1:{port}")).ok()?;
    Some(
        ureq::Agent::config_builder()
            .proxy(Some(proxy))
            .http_status_as_error(false)
            .max_redirects(5)
            .timeout_global(Some(PROBE_TIMEOUT))
            .build()
            .into(),
    )
}

fn read_bounded_text(mut response: ureq::http::Response<ureq::Body>, limit: u64) -> (u16, String) {
    let status = response.status().as_u16();
    let mut bytes = Vec::new();
    let _ = response
        .body_mut()
        .as_reader()
        .take(limit)
        .read_to_end(&mut bytes);
    let body = String::from_utf8_lossy(&bytes).into_owned();
    (status, body)
}

pub fn parse_cloudflare_trace_loc(body: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let code = line.strip_prefix("loc=")?.trim();
        if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
            Some(code.to_ascii_uppercase())
        } else {
            None
        }
    })
}

fn extract_region_marker(body: &str, key: &str) -> Option<String> {
    let idx = body.find(key)?;
    let rest = &body[idx + key.len()..];
    let code: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_alphabetic())
        .take(2)
        .collect();
    if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(code.to_ascii_uppercase())
    } else {
        None
    }
}

fn classify_service(id: &str, status: u16, body: &str) -> (MediaStatus, Option<String>) {
    match id {
        "chatgpt" | "claude" => {
            let loc = parse_cloudflare_trace_loc(body);
            let blocked_region = matches!(
                loc.as_deref(),
                Some("CN" | "HK" | "MO" | "RU" | "BY" | "KP" | "IR" | "SY")
            );
            if status == 200 && !blocked_region {
                (MediaStatus::Unlocked, loc)
            } else if status == 403 || blocked_region {
                (MediaStatus::Blocked, loc)
            } else {
                (MediaStatus::Failed, loc)
            }
        }
        "netflix" => {
            let region = extract_region_marker(body, "\"country\":\"")
                .or_else(|| extract_region_marker(body, "locale\":\""));
            match status {
                200 => (MediaStatus::Unlocked, region),
                404 => (MediaStatus::OriginalsOnly, region),
                403 => (MediaStatus::Blocked, region),
                _ => (MediaStatus::Failed, region),
            }
        }
        "youtube" => {
            let region = extract_region_marker(body, "\"countryCode\":\"");
            if status == 200 {
                if body.contains("Premium is not available in your country")
                    || body.contains("not available in your country")
                {
                    (MediaStatus::Blocked, region)
                } else {
                    (MediaStatus::Unlocked, region)
                }
            } else if status == 403 {
                (MediaStatus::Blocked, region)
            } else {
                (MediaStatus::Failed, region)
            }
        }
        "bilibili" => {
            if status == 200 {
                if body.contains("\"code\":0") {
                    (MediaStatus::Unlocked, Some("CN".into()))
                } else {
                    (MediaStatus::Blocked, None)
                }
            } else {
                (MediaStatus::Failed, None)
            }
        }
        "gemini" => {
            let region = extract_region_marker(body, "\"countryCode\":\"");
            if status == 200 {
                if body.contains("isn't currently supported in your country")
                    || body.contains("not available in your country")
                {
                    (MediaStatus::Blocked, region)
                } else {
                    (MediaStatus::Unlocked, region)
                }
            } else if status == 403 {
                (MediaStatus::Blocked, region)
            } else {
                (MediaStatus::Failed, region)
            }
        }
        "steam" => {
            let region = extract_region_marker(body, "steamCountry=");
            if status == 200 {
                (MediaStatus::Unlocked, region)
            } else if status == 403 {
                (MediaStatus::Blocked, region)
            } else {
                (MediaStatus::Failed, region)
            }
        }
        _ => {
            let region = extract_region_marker(body, "\"countryCode\":\"")
                .or_else(|| extract_region_marker(body, "\"country\":\""));
            match status {
                200..=299 => {
                    if body.contains("not available in your region")
                        || body.contains("not available in your country")
                        || body.contains("service is not available")
                    {
                        (MediaStatus::Blocked, region)
                    } else {
                        (MediaStatus::Unlocked, region)
                    }
                }
                403 | 451 => (MediaStatus::Blocked, region),
                _ => (MediaStatus::Failed, region),
            }
        }
    }
}

pub fn probe_service(port: u16, service_id: &str) -> MediaResult {
    let checked_at = Some(utc_timestamp_now());
    let Some(service) = MEDIA_SERVICES.iter().find(|s| s.id == service_id) else {
        return MediaResult {
            id: service_id.to_owned(),
            status: MediaStatus::Failed,
            region: None,
            elapsed_ms: None,
            checked_at,
        };
    };
    let Some(agent) = proxy_agent(port) else {
        return MediaResult {
            id: service.id.to_owned(),
            status: MediaStatus::Failed,
            region: None,
            elapsed_ms: None,
            checked_at,
        };
    };
    let started = Instant::now();
    match agent
        .get(service.url)
        .header("User-Agent", USER_AGENT)
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()
    {
        Ok(response) => {
            let elapsed_ms = Some(started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32);
            let (code, body) = read_bounded_text(response, MAX_BODY_BYTES);
            let (status, region) = classify_service(service.id, code, &body);
            MediaResult {
                id: service.id.to_owned(),
                status,
                region,
                elapsed_ms,
                checked_at,
            }
        }
        Err(ureq::Error::Timeout(_)) => MediaResult {
            id: service.id.to_owned(),
            status: MediaStatus::TimedOut,
            region: None,
            elapsed_ms: None,
            checked_at,
        },
        Err(_) => MediaResult {
            id: service.id.to_owned(),
            status: MediaStatus::Failed,
            region: None,
            elapsed_ms: None,
            checked_at,
        },
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SiteTarget {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
}

pub const SITE_TARGETS: [SiteTarget; 4] = [
    SiteTarget {
        id: "google",
        name: "Google",
        url: "https://www.gstatic.com/generate_204",
    },
    SiteTarget {
        id: "github",
        name: "GitHub",
        url: "https://github.com/robots.txt",
    },
    SiteTarget {
        id: "cloudflare",
        name: "Cloudflare",
        url: "https://www.cloudflare.com/cdn-cgi/trace",
    },
    SiteTarget {
        id: "youtube",
        name: "YouTube",
        url: "https://www.youtube.com/generate_204",
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SiteStatus {
    #[default]
    Idle,
    Checking,
    Reachable(u32),
    TimedOut,
    Failed,
}

pub fn probe_site(port: u16, site_id: &str) -> SiteStatus {
    let Some(site) = SITE_TARGETS.iter().find(|s| s.id == site_id) else {
        return SiteStatus::Failed;
    };
    let Some(agent) = proxy_agent(port) else {
        return SiteStatus::Failed;
    };
    let started = Instant::now();
    match agent.get(site.url).header("User-Agent", USER_AGENT).call() {
        Ok(response) => {
            let status = response.status().as_u16();
            let ms = started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
            if (200..400).contains(&status) {
                SiteStatus::Reachable(ms.max(1))
            } else {
                SiteStatus::Failed
            }
        }
        Err(ureq::Error::Timeout(_)) => SiteStatus::TimedOut,
        Err(_) => SiteStatus::Failed,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitIpInfo {
    pub ip: String,
    pub country: String,
    pub country_code: String,
    pub region: String,
    pub city: String,
    pub asn: String,
    pub org: String,
    pub checked_at: String,
}

#[derive(Deserialize)]
struct IpWhoResponse {
    #[serde(default)]
    success: Option<bool>,
    #[serde(default)]
    ip: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    country_code: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    connection: Option<IpWhoConnection>,
}

#[derive(Deserialize)]
struct IpWhoConnection {
    #[serde(default)]
    asn: Option<u64>,
    #[serde(default)]
    org: String,
    #[serde(default)]
    isp: String,
}

#[derive(Deserialize)]
struct IpApiResponse {
    #[serde(default)]
    ip: String,
    #[serde(default)]
    country_name: String,
    #[serde(default)]
    country_code: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    asn: String,
    #[serde(default)]
    org: String,
}

fn sanitize_field(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(96)
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn parse_ipwho_json(body: &str, checked_at: String) -> Option<ExitIpInfo> {
    let parsed: IpWhoResponse = serde_json::from_str(body).ok()?;
    if parsed.success == Some(false) || parsed.ip.trim().is_empty() {
        return None;
    }
    let (asn, org) = parsed.connection.map_or_else(
        || (String::new(), String::new()),
        |conn| {
            let asn = conn.asn.map(|n| format!("AS{n}")).unwrap_or_default();
            let org = if conn.org.trim().is_empty() {
                conn.isp
            } else {
                conn.org
            };
            (sanitize_field(&asn), sanitize_field(&org))
        },
    );
    Some(ExitIpInfo {
        ip: sanitize_field(&parsed.ip),
        country: sanitize_field(&parsed.country),
        country_code: sanitize_field(&parsed.country_code).to_ascii_uppercase(),
        region: sanitize_field(&parsed.region),
        city: sanitize_field(&parsed.city),
        asn,
        org,
        checked_at,
    })
}

pub fn parse_ipapi_json(body: &str, checked_at: String) -> Option<ExitIpInfo> {
    let parsed: IpApiResponse = serde_json::from_str(body).ok()?;
    if parsed.ip.trim().is_empty() {
        return None;
    }
    Some(ExitIpInfo {
        ip: sanitize_field(&parsed.ip),
        country: sanitize_field(&parsed.country_name),
        country_code: sanitize_field(&parsed.country_code).to_ascii_uppercase(),
        region: sanitize_field(&parsed.region),
        city: sanitize_field(&parsed.city),
        asn: sanitize_field(&parsed.asn),
        org: sanitize_field(&parsed.org),
        checked_at,
    })
}

pub fn fetch_exit_ip(port: u16) -> Option<ExitIpInfo> {
    let agent = proxy_agent(port)?;
    let checked_at = utc_timestamp_now();
    if let Ok(resp) = agent
        .get("https://ipwho.is/")
        .header("User-Agent", USER_AGENT)
        .call()
    {
        let (code, body) = read_bounded_text(resp, MAX_JSON_BYTES);
        if code == 200
            && let Some(info) = parse_ipwho_json(&body, checked_at.clone())
        {
            return Some(info);
        }
    }
    if let Ok(resp) = agent
        .get("https://ipapi.co/json/")
        .header("User-Agent", USER_AGENT)
        .call()
    {
        let (code, body) = read_bounded_text(resp, MAX_JSON_BYTES);
        if code == 200
            && let Some(info) = parse_ipapi_json(&body, checked_at)
        {
            return Some(info);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_contains_thirteen_unique_services() {
        assert_eq!(MEDIA_SERVICES.len(), 13);
        let ids: HashSet<_> = MEDIA_SERVICES.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), 13);
        let defaults = default_media_results();
        assert_eq!(defaults.len(), 13);
    }

    #[test]
    fn cloudflare_trace_extracts_country_code_and_classifies_ai() {
        let trace = "fl=29f\nh=chatgpt.com\nip=1.2.3.4\nloc=jp\ntls=TLSv1.3\n";
        assert_eq!(parse_cloudflare_trace_loc(trace), Some("JP".to_owned()));
        assert_eq!(
            classify_service("chatgpt", 200, trace),
            (MediaStatus::Unlocked, Some("JP".to_owned()))
        );
        let blocked = "loc=HK\n";
        assert_eq!(
            classify_service("claude", 200, blocked),
            (MediaStatus::Blocked, Some("HK".to_owned()))
        );
    }

    #[test]
    fn parses_ipwho_and_ipapi_payloads() {
        let ipwho = r#"{"success":true,"ip":"203.0.113.5","country":"Japan","country_code":"jp","region":"Tokyo","city":"Tokyo","connection":{"asn":13335,"org":"Cloudflare, Inc."}}"#;
        let parsed = parse_ipwho_json(ipwho, "2026-01-01 00:00:00 UTC".into()).unwrap();
        assert_eq!(parsed.ip, "203.0.113.5");
        assert_eq!(parsed.country_code, "JP");
        assert_eq!(parsed.asn, "AS13335");
        assert_eq!(parsed.org, "Cloudflare, Inc.");

        let ipapi = r#"{"ip":"198.51.100.7","country_name":"Singapore","country_code":"sg","region":"Central","city":"Singapore","asn":"AS15169","org":"Google LLC"}"#;
        let parsed = parse_ipapi_json(ipapi, "2026-01-01 00:00:00 UTC".into()).unwrap();
        assert_eq!(parsed.country, "Singapore");
        assert_eq!(parsed.country_code, "SG");
        assert_eq!(parsed.asn, "AS15169");
    }

    #[test]
    fn merge_saved_results_resets_interrupted_checking_state() {
        let saved = vec![
            MediaResult {
                id: "netflix".into(),
                status: MediaStatus::Unlocked,
                region: Some("US".into()),
                elapsed_ms: Some(120),
                checked_at: Some("2026-01-01 00:00:00 UTC".into()),
            },
            MediaResult {
                id: "claude".into(),
                status: MediaStatus::Checking,
                region: None,
                elapsed_ms: None,
                checked_at: None,
            },
        ];
        let merged = merge_saved_media_results(&saved);
        assert_eq!(merged.len(), 13);
        assert_eq!(merged[0].status, MediaStatus::Unlocked);
        let claude = merged.iter().find(|r| r.id == "claude").unwrap();
        assert_eq!(claude.status, MediaStatus::Pending);
    }
}
