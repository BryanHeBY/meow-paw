//! Bounded subscription downloads. Fetching does not persist or apply a profile.

use crate::profile::{MAX_PROFILE_BYTES, Profile, ProfileError};
use std::{fmt, io::Read, time::Duration};
use url::Url;

#[derive(Debug)]
pub enum DownloadError {
    InvalidUrl,
    Request,
    TooLarge,
    InvalidText,
    InvalidProfile(ProfileError),
    NoProxies,
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl => f.write_str("Enter an HTTPS subscription URL without user info"),
            Self::Request => f.write_str("Could not download the subscription"),
            Self::TooLarge => f.write_str("Subscription profile exceeds the size limit"),
            Self::InvalidText => f.write_str("Subscription did not return UTF-8 text"),
            Self::InvalidProfile(error) => error.fmt(f),
            Self::NoProxies => f.write_str("Subscription has no proxies or proxy providers"),
        }
    }
}

impl std::error::Error for DownloadError {}

/// Not Debug: the returned profile may include proxy credentials.
pub struct Download {
    pub yaml: String,
    pub suggested_interval_minutes: Option<u32>,
    pub user_info: Option<SubscriptionUserInfo>,
    pub suggested_name: Option<String>,
    pub web_page_url: Option<String>,
}

/// Numeric provider metadata only. Never keep the original header text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SubscriptionUserInfo {
    pub traffic: Option<TrafficUsage>,
    pub expires_unix: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TrafficUsage {
    pub used_bytes: u64,
    pub total_bytes: u64,
}

fn parse_user_info(header: &str) -> Option<SubscriptionUserInfo> {
    if header.len() > 2048 {
        return None;
    }
    // Distinguish absent from malformed or duplicate values. Ambiguous fields
    // must not override valid values or manufacture a quota/expiry.
    let (mut upload, mut download, mut total, mut expire) = (None, None, None, None);
    for field in header.split(';') {
        let Some((name, value)) = field.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let slot = match name.trim() {
            "upload" => &mut upload,
            "download" => &mut download,
            "total" => &mut total,
            "expire" => &mut expire,
            _ => continue,
        };
        *slot = Some(
            if slot.is_none() && value.bytes().all(|byte| byte.is_ascii_digit()) {
                value.parse::<u64>().ok()
            } else {
                None
            },
        );
    }
    let traffic = (|| {
        let total_bytes = total.flatten().filter(|&bytes| bytes > 0)?;
        let used_bytes = upload.flatten()?.checked_add(download.flatten()?)?;
        Some(TrafficUsage {
            used_bytes,
            total_bytes,
        })
    })();
    let expires_unix = expire
        .flatten()
        .and_then(|value| i64::try_from(value).ok())
        .filter(|value| *value > 0 && time::OffsetDateTime::from_unix_timestamp(*value).is_ok());
    (traffic.is_some() || expires_unix.is_some()).then_some(SubscriptionUserInfo {
        traffic,
        expires_unix,
    })
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            let byte = u8::from_str_radix(hex, 16).ok()?;
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn sanitize_suggested_name(raw: &str) -> Option<String> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    let trimmed = base
        .strip_suffix(".yaml")
        .or_else(|| base.strip_suffix(".YAML"))
        .or_else(|| base.strip_suffix(".yml"))
        .or_else(|| base.strip_suffix(".YML"))
        .unwrap_or(base)
        .trim();
    let cleaned: String = trimmed
        .chars()
        .filter(|ch| !ch.is_control())
        .take(80)
        .collect();
    let cleaned = cleaned.trim().to_owned();
    (!cleaned.is_empty()).then_some(cleaned)
}

fn parse_content_disposition_name(header: &str) -> Option<String> {
    if header.len() > 512 {
        return None;
    }
    let mut plain = None;
    for part in header.split(';') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if key.eq_ignore_ascii_case("filename*") {
            let raw = value.trim_matches('"');
            let encoded = raw.split_once("''").map(|(_, rest)| rest).unwrap_or(raw);
            if let Some(decoded) = percent_decode_utf8(encoded)
                && let Some(name) = sanitize_suggested_name(&decoded)
            {
                return Some(name);
            }
        } else if key.eq_ignore_ascii_case("filename") && plain.is_none() {
            let unquoted = value.trim_matches('"');
            plain = percent_decode_utf8(unquoted)
                .and_then(|s| sanitize_suggested_name(&s))
                .or_else(|| sanitize_suggested_name(unquoted));
        }
    }
    plain
}

fn parse_web_page_url(header: &str) -> Option<String> {
    let trimmed = header.trim();
    if trimmed.is_empty() || trimmed.len() > 512 || trimmed.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(trimmed).ok()?;
    if url.scheme() != "https"
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(url.into())
}

pub fn fetch(input: &str) -> Result<Download, DownloadError> {
    fetch_via_proxy(input, None)
}

pub fn fetch_via_proxy(input: &str, proxy_port: Option<u16>) -> Result<Download, DownloadError> {
    let url = parse_url(input)?;
    let mut builder = fetch_client_builder();
    if let Some(port) = proxy_port {
        let proxy = ureq::Proxy::new(&format!("http://127.0.0.1:{port}"))
            .map_err(|_| DownloadError::Request)?;
        builder = builder.proxy(Some(proxy));
    }
    let agent = builder.build().into();
    fetch_with(&agent, &url)
}

fn fetch_client_builder() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(4)
        .timeout_global(Some(Duration::from_secs(20)))
}

#[cfg(all(test, target_os = "linux"))]
mod https_import_test;

pub(crate) fn parse_url(input: &str) -> Result<Url, DownloadError> {
    let url = Url::parse(input.trim()).map_err(|_| DownloadError::InvalidUrl)?;
    if url.scheme() != "https"
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(DownloadError::InvalidUrl);
    }
    Ok(url)
}

fn fetch_with(agent: &ureq::Agent, url: &Url) -> Result<Download, DownloadError> {
    // Transport errors can include a secret URL or token, so do not keep or display them.
    let response = agent
        .get(url.as_str())
        .header(
            "User-Agent",
            concat!("Meow-Paw/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|_| DownloadError::Request)?;
    if response.status() != 200 {
        return Err(DownloadError::Request);
    }
    let suggested_interval_minutes = response
        .headers()
        .get("profile-update-interval")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|hours| *hours > 0)
        .and_then(|hours| hours.checked_mul(60));
    let mut user_info_headers = response.headers().get_all("subscription-userinfo").iter();
    let user_info = user_info_headers
        .next()
        .filter(|_| user_info_headers.next().is_none())
        .and_then(|value| value.to_str().ok())
        .and_then(parse_user_info);
    let suggested_name = response
        .headers()
        .get("content-disposition")
        .and_then(|value| value.to_str().ok())
        .and_then(parse_content_disposition_name);
    let web_page_url = response
        .headers()
        .get("profile-web-page-url")
        .and_then(|value| value.to_str().ok())
        .and_then(parse_web_page_url);
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_PROFILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| DownloadError::Request)?;
    if bytes.len() > MAX_PROFILE_BYTES {
        return Err(DownloadError::TooLarge);
    }
    let yaml = String::from_utf8(bytes).map_err(|_| DownloadError::InvalidText)?;
    let profile = Profile::parse(&yaml).map_err(DownloadError::InvalidProfile)?;
    if !profile.has_subscription_content() {
        return Err(DownloadError::NoProxies);
    }
    Ok(Download {
        yaml,
        suggested_interval_minutes,
        user_info,
        suggested_name,
        web_page_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener, thread};

    fn fixture(status: &str, headers: &str, body: &str) -> Result<Download, DownloadError> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!(
            "http://{}/profile?secret=hidden",
            listener.local_addr().unwrap()
        ))
        .unwrap();
        let response = format!(
            "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len(),
        );
        let worker = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") && request.len() < 8192 {
                let mut byte = [0];
                socket.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            socket.write_all(response.as_bytes()).ok();
        });
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .into();
        let result = fetch_with(&agent, &url);
        worker.join().unwrap();
        result
    }

    #[test]
    fn downloads_a_clash_profile_with_an_interval_hint() {
        let yaml = "proxies: [{name: Test, type: direct}]\n";
        let headers = concat!(
            "Profile-Update-Interval: 2\r\n",
            "Content-Disposition: attachment; filename*=UTF-8''My%20Airport.yaml\r\n",
            "profile-web-page-url: https://portal.example.test/home\r\n",
        );
        let result = fixture("200 OK", headers, yaml).unwrap();
        assert_eq!(result.yaml, yaml);
        assert_eq!(result.suggested_interval_minutes, Some(120));
        assert_eq!(result.suggested_name.as_deref(), Some("My Airport"));
        assert_eq!(
            result.web_page_url.as_deref(),
            Some("https://portal.example.test/home")
        );
        let unsafe_url = fixture(
            "200 OK",
            "profile-web-page-url: javascript:alert(1)\r\n",
            yaml,
        )
        .unwrap();
        assert_eq!(unsafe_url.web_page_url, None);
        let overflow = fixture("200 OK", "profile-update-interval: 4294967295\r\n", yaml).unwrap();
        assert_eq!(overflow.suggested_interval_minutes, None);
    }

    #[test]
    fn only_valid_provider_reported_usage_and_expiry_are_captured() {
        let yaml = "proxies: [{name: Fixture, type: direct}]";
        let headers = "Subscription-Userinfo: upload=100; download=234; total=400; expire=1800000000; server=ignored\r\n";
        let info = fixture("200 OK", headers, yaml).unwrap().user_info.unwrap();
        assert_eq!(
            info.traffic,
            Some(TrafficUsage {
                used_bytes: 334,
                total_bytes: 400
            })
        );
        assert_eq!(info.expires_unix, Some(1_800_000_000));
        for (header, expiry) in [
            ("upload=0; total=100", None),
            ("upload=0; download=0; total=0; expire=0", None),
            (
                "upload=1; download=18446744073709551615; total=10; expire=1800000000",
                Some(1_800_000_000),
            ),
            (
                "upload=1; upload=2; download=0; total=10; expire=1800000000",
                Some(1_800_000_000),
            ),
            ("expire=1800000000; expire=1900000000", None),
            ("expire=9223372036854775807", None),
        ] {
            let info = parse_user_info(header);
            assert_eq!(info.and_then(|info| info.traffic), None, "{header}");
            assert_eq!(info.and_then(|info| info.expires_unix), expiry, "{header}");
        }
        assert!(fixture("200 OK", "Subscription-Userinfo: expire=1800000000\r\nSubscription-Userinfo: expire=1900000000\r\n", yaml)
            .unwrap().user_info.is_none());
    }

    #[test]
    fn rejects_html_partial_downloads_and_unrelated_yamls() {
        assert!(matches!(
            fixture("200 OK", "", "<html>bad subscription</html>"),
            Err(DownloadError::InvalidProfile(_))
        ));
        assert!(matches!(
            fixture("206 Partial Content", "", "proxies: [{name: Test}]"),
            Err(DownloadError::Request)
        ));
        assert!(matches!(
            fixture("200 OK", "", "error: unavailable"),
            Err(DownloadError::NoProxies)
        ));
    }

    #[test]
    fn rejects_unencrypted_or_userinfo_urls_without_echoing_secrets() {
        for url in [
            "http://example.com/?token=password",
            "https://user:password@example.com",
            "ftp://example.com/?token=password",
            "https://example.com/#password",
        ] {
            assert!(matches!(parse_url(url), Err(DownloadError::InvalidUrl)));
        }
        assert!(parse_url(" https://example.com/?token=password ").is_ok());
        assert!(matches!(
            fetch_via_proxy("http://example.com/sub", Some(7890)),
            Err(DownloadError::InvalidUrl)
        ));
    }
}
