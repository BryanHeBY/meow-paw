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
        let result = fixture("200 OK", "Profile-Update-Interval: 2\r\n", yaml).unwrap();
        assert_eq!(result.yaml, yaml);
        assert_eq!(result.suggested_interval_minutes, Some(120));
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
