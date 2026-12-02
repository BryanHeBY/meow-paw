//! Media/AI unlock checks, website latency probes, and exit IP detection over the local proxy.
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    time::{Duration, Instant},
};

const PROBE_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_BODY_BYTES: u64 = 1024 * 1024;
const MAX_JSON_BYTES: u64 = 64 * 1024;
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";
const AI_BLOCKED_CODES: &[&str] = &["AF", "BY", "CN", "CU", "HK", "IR", "KP", "MO", "RU", "SY"];
const GEMINI_BLOCKED_ISO3: &[&str] = &[
    "CHN", "RUS", "BLR", "CUB", "IRN", "PRK", "SYR", "HKG", "MAC",
];
const DISNEY_AUTH_HEADER: &str =
    "Bearer ZGlzbmV5JmJyb3dzZXImMS4wLjA.Cu56AgSfBTDag5NiRA81oLHkDZfu5L3CKadnefEAY84";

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
    Unverified,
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

pub const MEDIA_SERVICES: [MediaService; 16] = [
    MediaService {
        id: "netflix",
        name: "Netflix",
        category: MediaCategory::Streaming,
        url: "https://www.netflix.com/title/81280792",
    },
    MediaService {
        id: "youtube",
        name: "YouTube Premium",
        category: MediaCategory::Streaming,
        url: "https://www.youtube.com/premium?hl=en",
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
        url: "https://startup.core.indazn.com/misl/v5/Startup",
    },
    MediaService {
        id: "spotify",
        name: "Spotify",
        category: MediaCategory::Streaming,
        url: "https://www.spotify.com/api/content/v1/country-selector?platform=web&format=json",
    },
    MediaService {
        id: "bilibili",
        name: "Bilibili · Mainland China",
        category: MediaCategory::Streaming,
        url: "https://api.bilibili.com/pgc/player/web/playurl?avid=82846771&qn=0&type=&otype=json&ep_id=307247&fourk=1&fnver=0&fnval=16&module=bangumi",
    },
    MediaService {
        id: "bilibili-hk-mo-tw",
        name: "Bilibili · HK, Macao, Taiwan",
        category: MediaCategory::Streaming,
        url: "https://api.bilibili.com/pgc/player/web/playurl?avid=18281381&cid=29892777&ep_id=183799&qn=0&fnval=16&module=bangumi",
    },
    MediaService {
        id: "bahamut",
        name: "Bahamut Anime",
        category: MediaCategory::Streaming,
        url: "https://ani.gamer.com.tw/",
    },
    MediaService {
        id: "tiktok",
        name: "TikTok",
        category: MediaCategory::Streaming,
        url: "https://www.tiktok.com/cdn-cgi/trace",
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
        id: "muse",
        name: "Muse AI",
        category: MediaCategory::Ai,
        url: "https://muse.ai/",
    },
    MediaService {
        id: "copilot",
        name: "GitHub Copilot",
        category: MediaCategory::Ai,
        url: "https://api.githubcopilot.com/_ping",
    },
    MediaService {
        id: "steam",
        name: "Steam Store",
        category: MediaCategory::Platform,
        url: "https://store.steampowered.com/",
    },
];

pub fn region_flag_emoji(code: &str) -> Option<String> {
    let upper = code.trim().to_ascii_uppercase();
    let iso2: &str = match upper.as_str() {
        "USA" => "US",
        "JPN" => "JP",
        "SGP" => "SG",
        "TWN" => "TW",
        "HKG" => "HK",
        "MAC" => "MO",
        "CHN" => "CN",
        "GBR" => "GB",
        "KOR" => "KR",
        "DEU" => "DE",
        "FRA" => "FR",
        "CAN" => "CA",
        "AUS" => "AU",
        "NLD" => "NL",
        "RUS" => "RU",
        "IND" => "IN",
        "BRA" => "BR",
        "ITA" => "IT",
        "ESP" => "ES",
        "SWE" => "SE",
        "CHE" => "CH",
        "TUR" => "TR",
        "MYS" => "MY",
        "THA" => "TH",
        "VNM" => "VN",
        "PHL" => "PH",
        "IDN" => "ID",
        other if other.len() == 2 && other.chars().all(|c| c.is_ascii_uppercase()) => other,
        _ => return None,
    };
    let mut bytes = iso2.bytes();
    let a = char::from_u32(0x1F1E6 + u32::from(bytes.next()? - b'A'))?;
    let b = char::from_u32(0x1F1E6 + u32::from(bytes.next()? - b'A'))?;
    Some(format!("{a}{b}"))
}

pub fn format_region_with_flag(code: &str) -> String {
    match region_flag_emoji(code) {
        Some(flag) => format!("{flag} {code}"),
        None => code.to_owned(),
    }
}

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

fn proxy_agent_with_redirects(port: u16, max_redirects: u32) -> Option<ureq::Agent> {
    let proxy = ureq::Proxy::new(&format!("http://127.0.0.1:{port}")).ok()?;
    Some(
        ureq::Agent::config_builder()
            .proxy(Some(proxy))
            .http_status_as_error(false)
            .max_redirects(max_redirects)
            .timeout_global(Some(PROBE_TIMEOUT))
            .build()
            .into(),
    )
}

fn proxy_agent(port: u16) -> Option<ureq::Agent> {
    proxy_agent_with_redirects(port, 5)
}

struct ProbeHttpResponse {
    status: u16,
    location: Option<String>,
    set_cookies: Vec<String>,
    body: String,
}

fn read_probe_response(
    mut response: ureq::http::Response<ureq::Body>,
    limit: u64,
) -> ProbeHttpResponse {
    let status = response.status().as_u16();
    let location = response
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let set_cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    let mut bytes = Vec::new();
    let _ = response
        .body_mut()
        .as_reader()
        .take(limit)
        .read_to_end(&mut bytes);
    let body = String::from_utf8_lossy(&bytes).into_owned();
    ProbeHttpResponse {
        status,
        location,
        set_cookies,
        body,
    }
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

/// Strictly extract `"<key>":"<value>"` stopping at the closing quote so empty values
/// (`""`) never leak into the next JSON key.
fn extract_quoted_field<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("\"{key}\":\"");
    let (_, rest) = body.split_once(&pattern)?;
    let (value, _) = rest.split_once('"')?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn extract_country_code_from_html(body: &str) -> Option<String> {
    let rest = body
        .split_once("id=\"country-code\"")
        .or_else(|| body.split_once("id='country-code'"))?
        .1;
    let value = rest.split_once('>')?.1.split_once('<')?.0.trim();
    if (2..=3).contains(&value.len()) && value.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(value.to_ascii_uppercase())
    } else {
        None
    }
}

fn extract_steam_cookie_region(set_cookies: &[String]) -> Option<String> {
    for cookie in set_cookies {
        if let Some((_, rest)) = cookie.split_once("steamCountry=") {
            let code = rest.split(['%', '|', ';']).next().unwrap_or("").trim();
            if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
                return Some(code.to_ascii_uppercase());
            }
        }
    }
    None
}

fn extract_netflix_location_region(location: Option<&str>) -> String {
    location
        .and_then(|loc| loc.split('/').nth(3))
        .and_then(|seg| seg.split('-').next())
        .filter(|code| code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
        .unwrap_or_else(|| "US".into())
}

fn classify_service(id: &str, status: u16, body: &str) -> (MediaStatus, Option<String>) {
    let lower = body.to_ascii_lowercase();
    match id {
        "chatgpt" | "claude" => {
            let Some(loc) = parse_cloudflare_trace_loc(body) else {
                return if status == 403 {
                    (MediaStatus::Blocked, None)
                } else {
                    (MediaStatus::Failed, None)
                };
            };
            let blocked_region = AI_BLOCKED_CODES.contains(&loc.as_str());
            if status == 200 && !blocked_region {
                (MediaStatus::Unlocked, Some(loc))
            } else if status == 403 || blocked_region {
                (MediaStatus::Blocked, Some(loc))
            } else {
                (MediaStatus::Failed, Some(loc))
            }
        }
        "youtube" => {
            let region = ["GL", "countryCode", "country_code"]
                .iter()
                .find_map(|key| extract_quoted_field(body, key))
                .filter(|v| v.len() == 2 && v.chars().all(|c| c.is_ascii_alphabetic()))
                .map(str::to_ascii_uppercase)
                .or_else(|| extract_country_code_from_html(body));
            if [
                "youtube premium is not available in your country",
                "premium is not available in your country",
                "premium is not available in your region",
            ]
            .iter()
            .any(|text| lower.contains(text))
                || status == 403
            {
                (MediaStatus::Blocked, region)
            } else if (200..=299).contains(&status)
                && ["youtube premium", "ad-free", "\"browseid\":\"spunlimited\""]
                    .iter()
                    .any(|text| lower.contains(text))
            {
                (MediaStatus::Unlocked, region)
            } else {
                (MediaStatus::Failed, region)
            }
        }
        "bilibili" | "bilibili-hk-mo-tw" => {
            #[derive(Deserialize)]
            struct BiliReply {
                code: i64,
            }
            if status == 200 {
                match serde_json::from_str::<BiliReply>(body) {
                    Ok(reply) if reply.code == 0 => (
                        MediaStatus::Unlocked,
                        (id == "bilibili").then(|| "CN".into()),
                    ),
                    Ok(reply) if reply.code == -10403 => (MediaStatus::Blocked, None),
                    _ => (MediaStatus::Failed, None),
                }
            } else {
                (MediaStatus::Failed, None)
            }
        }
        "gemini" => {
            let code = body
                .split_once(",2,1,200,\"")
                .and_then(|(_, rest)| rest.get(..3))
                .filter(|code| code.bytes().all(|b| b.is_ascii_uppercase()));
            match code {
                Some(iso3) if GEMINI_BLOCKED_ISO3.contains(&iso3) => {
                    (MediaStatus::Blocked, Some(iso3.to_owned()))
                }
                Some(iso3) => (MediaStatus::Unlocked, Some(iso3.to_owned())),
                None if status == 403 => (MediaStatus::Blocked, None),
                None => (MediaStatus::Failed, None),
            }
        }
        "prime" => {
            if lower.contains("isservicerestricted") || status == 403 || status == 451 {
                return (MediaStatus::Blocked, None);
            }
            let region = extract_quoted_field(body, "currentTerritory")
                .filter(|v| v.len() == 2 && v.chars().all(|c| c.is_ascii_alphabetic()))
                .map(str::to_ascii_uppercase);
            match region {
                Some(code) if (200..=299).contains(&status) => (MediaStatus::Unlocked, Some(code)),
                _ => (MediaStatus::Failed, None),
            }
        }
        "spotify" => {
            if matches!(status, 403 | 451) || lower.contains("not available in your country") {
                return (MediaStatus::Blocked, None);
            }
            let region = extract_quoted_field(body, "countryCode")
                .filter(|v| v.len() == 2 && v.chars().all(|c| c.is_ascii_alphabetic()))
                .map(str::to_ascii_uppercase);
            if (200..=299).contains(&status) && region.is_some() {
                (MediaStatus::Unlocked, region)
            } else {
                (MediaStatus::Failed, region)
            }
        }
        "copilot" => {
            if matches!(status, 403 | 451) {
                (MediaStatus::Blocked, None)
            } else if status == 200 && body.contains("\"now\"") {
                (MediaStatus::Unlocked, None)
            } else {
                (MediaStatus::Failed, None)
            }
        }
        _ => {
            let region = extract_quoted_field(body, "countryCode")
                .or_else(|| extract_quoted_field(body, "country"))
                .filter(|v| v.len() == 2 && v.chars().all(|c| c.is_ascii_alphabetic()))
                .map(str::to_ascii_uppercase);
            match status {
                200..=299 => {
                    if lower.contains("not available in your region")
                        || lower.contains("not available in your country")
                        || lower.contains("service is not available")
                        || lower.contains("access denied")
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

fn find_json_str<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    match value {
        serde_json::Value::Object(map) => map
            .get(key)
            .and_then(serde_json::Value::as_str)
            .or_else(|| map.values().find_map(|v| find_json_str(v, key))),
        serde_json::Value::Array(arr) => arr.iter().find_map(|v| find_json_str(v, key)),
        _ => None,
    }
}

fn find_json_bool(value: &serde_json::Value, key: &str) -> Option<bool> {
    match value {
        serde_json::Value::Object(map) => map
            .get(key)
            .and_then(serde_json::Value::as_bool)
            .or_else(|| map.values().find_map(|v| find_json_bool(v, key))),
        serde_json::Value::Array(arr) => arr.iter().find_map(|v| find_json_bool(v, key)),
        _ => None,
    }
}

fn probe_netflix(port: u16) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let Some(no_redirect) = proxy_agent_with_redirects(port, 0) else {
        return Ok((MediaStatus::Failed, None));
    };
    let s1 = no_redirect
        .get("https://www.netflix.com/title/81280792")
        .header("User-Agent", USER_AGENT)
        .call()?
        .status()
        .as_u16();
    let s2 = no_redirect
        .get("https://www.netflix.com/title/70143836")
        .header("User-Agent", USER_AGENT)
        .call()?
        .status()
        .as_u16();
    if s1 == 404 && s2 == 404 {
        return Ok((MediaStatus::OriginalsOnly, None));
    }
    if s1 == 403 || s2 == 403 {
        return Ok((MediaStatus::Blocked, None));
    }
    if matches!(s1, 200 | 301 | 302) || matches!(s2, 200 | 301 | 302) {
        let region_resp = no_redirect
            .get("https://www.netflix.com/title/80018499")
            .header("User-Agent", USER_AGENT)
            .call();
        let region = region_resp.ok().map(|r| {
            let loc = r
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            extract_netflix_location_region(loc.as_deref())
        });
        return Ok((MediaStatus::Unlocked, region));
    }
    Ok((MediaStatus::Failed, None))
}

fn probe_chatgpt(agent: &ureq::Agent) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let trace_resp = agent
        .get("https://chatgpt.com/cdn-cgi/trace")
        .header("User-Agent", USER_AGENT)
        .call()?;
    let (trace_status, trace_body) = read_bounded_text(trace_resp, MAX_JSON_BYTES);
    let loc = parse_cloudflare_trace_loc(&trace_body);
    if trace_status == 403 {
        return Ok((MediaStatus::Blocked, loc));
    }
    if let Some(code) = loc.as_deref()
        && AI_BLOCKED_CODES.contains(&code)
    {
        return Ok((MediaStatus::Blocked, loc));
    }
    let comp_resp = agent
        .get("https://api.openai.com/compliance/cookie_requirements")
        .header("User-Agent", USER_AGENT)
        .call()?;
    let (comp_status, comp_body) = read_bounded_text(comp_resp, MAX_JSON_BYTES);
    if comp_status == 403
        || comp_body
            .to_ascii_lowercase()
            .contains("unsupported_country")
    {
        return Ok((MediaStatus::Blocked, loc));
    }
    if comp_status == 200 && loc.is_some() {
        Ok((MediaStatus::Unlocked, loc))
    } else {
        Ok((MediaStatus::Failed, loc))
    }
}

fn probe_disney(agent: &ureq::Agent) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let dev_resp = agent
        .post("https://disney.api.edge.bamgrid.com/devices")
        .header("User-Agent", USER_AGENT)
        .header("Authorization", DISNEY_AUTH_HEADER)
        .send_json(serde_json::json!({
            "deviceFamily": "browser",
            "applicationRuntime": "chrome",
            "deviceProfile": "windows",
            "attributes": {}
        }))?;
    let (dev_status, dev_body) = read_bounded_text(dev_resp, MAX_JSON_BYTES);
    if dev_status == 403 {
        return Ok((MediaStatus::Blocked, None));
    }
    let Some(assertion) = serde_json::from_str::<serde_json::Value>(&dev_body)
        .ok()
        .and_then(|v| {
            v.get("assertion")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
    else {
        return Ok((MediaStatus::Failed, None));
    };
    let tok_resp = agent
        .post("https://disney.api.edge.bamgrid.com/token")
        .header("User-Agent", USER_AGENT)
        .header("Authorization", DISNEY_AUTH_HEADER)
        .send_form([
            (
                "grant_type",
                "urn:ietf:params:oauth:grant-type:token-exchange",
            ),
            ("latitude", "0"),
            ("longitude", "0"),
            ("platform", "browser"),
            ("subject_token", assertion.as_str()),
            (
                "subject_token_type",
                "urn:bamtech:params:oauth:token-type:device",
            ),
        ])?;
    let (tok_status, tok_body) = read_bounded_text(tok_resp, MAX_JSON_BYTES);
    if tok_status == 403
        || tok_body.contains("forbidden-location")
        || tok_body.contains("403 ERROR")
    {
        return Ok((MediaStatus::Blocked, None));
    }
    let Some(refresh_token) = serde_json::from_str::<serde_json::Value>(&tok_body)
        .ok()
        .and_then(|v| {
            v.get("refresh_token")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
    else {
        return Ok((MediaStatus::Failed, None));
    };
    let gql_resp = agent
        .post("https://disney.api.edge.bamgrid.com/graph/v1/device/graphql")
        .header("User-Agent", USER_AGENT)
        .header("Authorization", DISNEY_AUTH_HEADER)
        .send_json(serde_json::json!({
            "query": "mutation refreshToken($input: RefreshTokenInput!) { refreshToken(refreshToken: $input) { activeSession { sessionId } } }",
            "variables": { "input": { "refreshToken": refresh_token } }
        }))?;
    let (gql_status, gql_body) = read_bounded_text(gql_resp, MAX_JSON_BYTES);
    if !(200..=299).contains(&gql_status) {
        return Ok((MediaStatus::Failed, None));
    }
    let Ok(data) = serde_json::from_str::<serde_json::Value>(&gql_body) else {
        return Ok((MediaStatus::Failed, None));
    };
    let Some(region) = find_json_str(&data, "countryCode").map(str::to_ascii_uppercase) else {
        return Ok((MediaStatus::Blocked, None));
    };
    if region == "JP" {
        return Ok((MediaStatus::Unlocked, Some(region)));
    }
    match find_json_bool(&data, "inSupportedLocation") {
        Some(true) => Ok((MediaStatus::Unlocked, Some(region))),
        Some(false) => Ok((MediaStatus::Blocked, Some(region))),
        None => Ok((MediaStatus::Failed, Some(region))),
    }
}

fn probe_dazn(agent: &ureq::Agent) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let resp = agent
        .post("https://startup.core.indazn.com/misl/v5/Startup")
        .header("User-Agent", USER_AGENT)
        .send_json(serde_json::json!({
            "LandingPageKey": "generic",
            "Languages": "en",
            "Platform": "web",
            "PlatformAttributes": {},
            "Manufacturer": "",
            "PromoCode": "",
            "Version": "2"
        }))?;
    let (status, body) = read_bounded_text(resp, MAX_JSON_BYTES);
    if matches!(status, 403 | 451) {
        return Ok((MediaStatus::Blocked, None));
    }
    let Ok(data) = serde_json::from_str::<serde_json::Value>(&body) else {
        return Ok((MediaStatus::Failed, None));
    };
    let region = find_json_str(&data, "GeolocatedCountry")
        .filter(|s| s.len() == 2 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase);
    match find_json_bool(&data, "isAllowed") {
        Some(true) => Ok((MediaStatus::Unlocked, region)),
        Some(false) => Ok((MediaStatus::Blocked, region)),
        None => Ok((MediaStatus::Failed, region)),
    }
}

fn probe_tiktok(agent: &ureq::Agent) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let trace_resp = agent
        .get("https://www.tiktok.com/cdn-cgi/trace")
        .header("User-Agent", USER_AGENT)
        .call()?;
    let (trace_status, trace_body) = read_bounded_text(trace_resp, MAX_JSON_BYTES);
    let trace_loc = parse_cloudflare_trace_loc(&trace_body);
    if matches!(trace_status, 403 | 451) || matches!(trace_loc.as_deref(), Some("CN" | "HK" | "MO"))
    {
        return Ok((MediaStatus::Blocked, trace_loc));
    }
    let home_resp = agent
        .get("https://www.tiktok.com/")
        .header("User-Agent", USER_AGENT)
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()?;
    let (home_status, home_body) = read_bounded_text(home_resp, MAX_BODY_BYTES);
    let lower = home_body.to_ascii_lowercase();
    let region = extract_quoted_field(&home_body, "region")
        .and_then(|v| v.split('-').next())
        .filter(|v| v.len() == 2 && v.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
        .or(trace_loc);
    if matches!(home_status, 403 | 451)
        || [
            "access denied",
            "not available in your region",
            "tiktok is not available",
        ]
        .iter()
        .any(|m| lower.contains(m))
    {
        Ok((MediaStatus::Blocked, region))
    } else if (200..=299).contains(&home_status) && region.is_some() {
        Ok((MediaStatus::Unlocked, region))
    } else {
        Ok((MediaStatus::Failed, region))
    }
}

fn probe_steam(agent: &ureq::Agent) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let resp = agent
        .get("https://store.steampowered.com/")
        .header("User-Agent", USER_AGENT)
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()?;
    let parsed = read_probe_response(resp, MAX_BODY_BYTES);
    let region = extract_steam_cookie_region(&parsed.set_cookies);
    if matches!(parsed.status, 403 | 451) {
        Ok((MediaStatus::Blocked, region))
    } else if parsed.status == 200
        && (region.is_some() || parsed.body.to_ascii_lowercase().contains("steampowered"))
    {
        Ok((MediaStatus::Unlocked, region))
    } else {
        Ok((MediaStatus::Failed, region))
    }
}

fn classify_muse(host: Option<&str>, status: u16, body: &str) -> MediaStatus {
    if host == Some("auth.muse.ai")
        || body.contains("static.facebook.com/images/logos")
        || body.contains("Sorry, something went wrong")
    {
        MediaStatus::Unverified
    } else if matches!(status, 403 | 451) {
        MediaStatus::Blocked
    } else if host == Some("muse.ai") && (200..300).contains(&status) {
        MediaStatus::Unlocked
    } else {
        MediaStatus::Failed
    }
}

fn probe_muse(
    agent: &ureq::Agent,
    url: &str,
) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    use ureq::ResponseExt as _;
    let response = agent.get(url).header("User-Agent", USER_AGENT).call()?;
    let host = response.get_uri().host().map(str::to_owned);
    let (status, body) = read_bounded_text(response, MAX_BODY_BYTES);
    Ok((classify_muse(host.as_deref(), status, &body), None))
}

fn probe_bahamut(
    agent: &ureq::Agent,
    url: &str,
) -> Result<(MediaStatus, Option<String>), ureq::Error> {
    let get = |path: &str| {
        agent
            .get(format!("{url}{path}"))
            .header("User-Agent", USER_AGENT)
    };
    let (status, body) = read_bounded_text(get("ajax/getdeviceid.php").call()?, MAX_JSON_BYTES);
    if !(200..300).contains(&status) {
        return Ok((MediaStatus::Failed, None));
    }
    let Some(device) = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|value| value.get("deviceid")?.as_str().map(str::to_owned))
        .filter(|id| !id.is_empty() && id.len() <= 128)
    else {
        return Ok((MediaStatus::Failed, None));
    };
    let (status, body) = read_bounded_text(
        get("ajax/token.php")
            .query("adID", "89422")
            .query("sn", "37783")
            .query("device", device.as_str())
            .call()?,
        MAX_JSON_BYTES,
    );
    let result = classify_bahamut(status, &body);
    let region = (result == MediaStatus::Unlocked)
        .then(|| {
            let (_, body) = read_bounded_text(get("").call().ok()?, MAX_BODY_BYTES);
            let code = body.split_once("data-geo=\"")?.1.split_once('"')?.0;
            (code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()))
                .then(|| code.to_ascii_uppercase())
        })
        .flatten();
    Ok((result, region))
}

fn classify_bahamut(status: u16, body: &str) -> MediaStatus {
    match status {
        403 | 451 => MediaStatus::Blocked,
        200..=299 => match serde_json::from_str::<serde_json::Value>(body) {
            Ok(response) if response.get("animeSn").is_some() => MediaStatus::Unlocked,
            Ok(response)
                if response.get("error").is_some() || response.get("message").is_some() =>
            {
                MediaStatus::Blocked
            }
            _ => MediaStatus::Failed,
        },
        _ => MediaStatus::Failed,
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
    let outcome: Result<(MediaStatus, Option<String>), ureq::Error> = match service.id {
        "netflix" => probe_netflix(port),
        "chatgpt" => probe_chatgpt(&agent),
        "disney" => probe_disney(&agent),
        "dazn" => probe_dazn(&agent),
        "tiktok" => probe_tiktok(&agent),
        "steam" => probe_steam(&agent),
        "muse" => probe_muse(&agent, service.url),
        "bahamut" => probe_bahamut(&agent, service.url),
        _ => agent
            .get(service.url)
            .header("User-Agent", USER_AGENT)
            .header("Accept-Language", "en-US,en;q=0.9")
            .call()
            .map(|response| {
                let parsed = read_probe_response(response, MAX_BODY_BYTES);
                let _ = parsed.location;
                classify_service(service.id, parsed.status, &parsed.body)
            }),
    };
    match outcome {
        Ok((status, region)) => {
            let elapsed_ms = Some(started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32);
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
    probe_site_url(port, site.url)
}

/// Measure a user-selected HTTPS site through the active local mixed port.
pub fn probe_site_url(port: u16, target: &str) -> SiteStatus {
    let Some(url) = super::parse_probe_url(target) else {
        return SiteStatus::Failed;
    };
    let Some(agent) = proxy_agent(port) else {
        return SiteStatus::Failed;
    };
    let started = Instant::now();
    match agent
        .get(url.as_str())
        .header("User-Agent", USER_AGENT)
        .call()
    {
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
    fn catalog_contains_unique_ids_and_keeps_existing_service_ids() {
        let ids: HashSet<_> = MEDIA_SERVICES.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), MEDIA_SERVICES.len());
        for id in [
            "bilibili",
            "bilibili-hk-mo-tw",
            "muse",
            "bahamut",
            "dazn",
            "copilot",
            "steam",
        ] {
            assert!(ids.contains(id), "{id}");
        }
        assert_eq!(default_media_results().len(), MEDIA_SERVICES.len());
    }

    #[test]
    fn new_media_checks_distinguish_availability_from_an_unverified_response() {
        assert_eq!(
            classify_service("bilibili-hk-mo-tw", 200, r#"{"code":0}"#),
            (MediaStatus::Unlocked, None)
        );
        assert_eq!(
            classify_service("bilibili", 200, r#"{"code":-10403}"#),
            (MediaStatus::Blocked, None)
        );
        assert_eq!(
            classify_muse(Some("auth.muse.ai"), 200, ""),
            MediaStatus::Unverified
        );
        assert_eq!(
            classify_muse(Some("unrelated.test"), 200, ""),
            MediaStatus::Failed
        );
        assert_eq!(
            classify_bahamut(200, r#"{"animeSn":37783}"#),
            MediaStatus::Unlocked
        );
        assert_eq!(
            classify_bahamut(200, r#"{"error":"region unavailable"}"#),
            MediaStatus::Blocked
        );
        assert_eq!(classify_bahamut(503, ""), MediaStatus::Failed);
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
        assert_eq!(merged.len(), MEDIA_SERVICES.len());
        assert_eq!(merged[0].status, MediaStatus::Unlocked);
        let claude = merged.iter().find(|r| r.id == "claude").unwrap();
        assert_eq!(claude.status, MediaStatus::Pending);
    }
}
