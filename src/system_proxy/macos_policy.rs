//! macOS service selection and ownership policy; no OS APIs are called here.
use super::{ProxyError, Snapshot};
use std::num::NonZeroU16;

// Only these keys are owned. Write adapters must copy all other dictionary
// values unchanged, and reject another active proxy before preparing a lease.
pub(super) const OWNED_KEYS: [[&str; 3]; 3] = [
    ["HTTPEnable", "HTTPProxy", "HTTPPort"],
    ["HTTPSEnable", "HTTPSProxy", "HTTPSPort"],
    ["SOCKSEnable", "SOCKSProxy", "SOCKSPort"],
];

pub(super) const ALTERNATE_ENABLE_KEYS: &[&str] = &[
    "ProxyAutoConfigEnable",
    "ProxyAutoDiscoveryEnable",
    "FTPEnable",
    "GopherEnable",
    "RTSPEnable",
];

pub(super) fn select_service<'a>(
    primary_v4: Option<&'a str>,
    primary_v6: Option<&'a str>,
) -> Result<&'a str, ProxyError> {
    let service = match (primary_v4, primary_v6) {
        (None, None) => return Err(ProxyError::Unsupported),
        (Some(left), Some(right)) if !left.eq_ignore_ascii_case(right) => {
            return Err(ProxyError::Conflict);
        }
        (Some(id), _) | (_, Some(id)) => id,
    };
    if valid_service_id(service) {
        Ok(service)
    } else {
        Err(ProxyError::Unsupported)
    }
}

fn valid_service_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

pub(super) fn desired_snapshot(
    before: &Snapshot,
    port: NonZeroU16,
) -> Result<Snapshot, ProxyError> {
    let [Some(service), fields @ ..] = before.0.as_slice() else {
        return Err(ProxyError::InvalidJournal);
    };
    if !valid_service_id(service)
        || fields.len() != OWNED_KEYS.len() * 3 + ALTERNATE_ENABLE_KEYS.len()
    {
        return Err(ProxyError::InvalidJournal);
    }

    // Even an identical foreign loopback proxy remains foreign. Never take
    // over a PAC, WPAD, or manual proxy just because it is on the same port.
    let enabled = |flag: &Option<String>| flag.as_deref().is_some_and(|value| value != "0");
    let (manual, alternate) = fields.split_at(OWNED_KEYS.len() * 3);
    if manual.chunks_exact(3).any(|protocol| enabled(&protocol[0])) || alternate.iter().any(enabled)
    {
        return Err(ProxyError::Conflict);
    }
    let mut next = before.clone();
    for protocol in next.0[1..1 + OWNED_KEYS.len() * 3].chunks_exact_mut(3) {
        protocol[0] = Some("1".to_owned());
        protocol[1] = Some("127.0.0.1".to_owned());
        protocol[2] = Some(port.get().to_string());
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIRST: &str = "8e615ae0-1e4f-43b4-8467-b36e0dfe996b";
    const SECOND: &str = "5910082d-6967-4fa0-a224-c73778267ee8";

    fn snapshot() -> Snapshot {
        let mut fields = vec![None; 1 + OWNED_KEYS.len() * 3 + ALTERNATE_ENABLE_KEYS.len()];
        fields[0] = Some(FIRST.to_owned());
        Snapshot(fields)
    }

    #[test]
    fn ipv6_only_works_but_conflicting_defaults_cannot_claim_proxy() {
        assert_eq!(select_service(None, Some(FIRST)).unwrap(), FIRST);
        assert_eq!(select_service(Some(FIRST), Some(FIRST)).unwrap(), FIRST);
        assert!(matches!(
            select_service(Some(FIRST), Some(SECOND)),
            Err(ProxyError::Conflict)
        ));
        assert!(matches!(
            select_service(Some("../different/path"), None),
            Err(ProxyError::Unsupported)
        ));
    }

    #[test]
    fn refuses_all_active_manual_and_automatic_proxy_modes() {
        let port = NonZeroU16::new(7890).unwrap();
        for index in [1, 4, 7].into_iter().chain(10..15) {
            let mut before = snapshot();
            before.0[index] = Some("1".into());
            assert!(matches!(
                desired_snapshot(&before, port),
                Err(ProxyError::Conflict)
            ));
        }
    }

    #[test]
    fn creates_only_paw_loopback_protocols_on_the_same_service() {
        let before = snapshot();
        let port = NonZeroU16::new(7890).unwrap();
        let after = desired_snapshot(&before, port).unwrap();
        assert_eq!(after.0[0].as_deref(), Some(FIRST));
        for settings in after.0[1..10].chunks_exact(3) {
            assert_eq!(settings[0].as_deref(), Some("1"));
            assert_eq!(settings[1].as_deref(), Some("127.0.0.1"));
            assert_eq!(settings[2].as_deref(), Some("7890"));
        }
        assert_eq!(after.0[10..], before.0[10..]);
        assert!(matches!(
            desired_snapshot(&after, port),
            Err(ProxyError::Conflict)
        ));
    }
}
