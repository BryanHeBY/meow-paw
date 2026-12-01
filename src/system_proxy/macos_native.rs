//! Native System Configuration reads and an authorized locked transaction.
//! Only read-only and denied-write paths run in tests.
use super::{ProxyError, Snapshot, macos_policy};
use std::{ffi::c_void, num::NonZeroU16, ptr};

type CfRef = *const c_void;
const UTF8: u32 = 0x0800_0100;
const NUMBER_I64: isize = 4;

#[link(name = "SystemConfiguration", kind = "framework")]
unsafe extern "C" {
    fn SCDynamicStoreCopyValue(store: CfRef, key: CfRef) -> CfRef;
    fn SCDynamicStoreCopyProxies(store: CfRef) -> CfRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: CfRef);
    fn CFGetTypeID(value: CfRef) -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetValue(value: CfRef, key: CfRef) -> CfRef;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetLength(string: CfRef) -> isize;
    fn CFStringCreateWithBytes(
        allocator: CfRef,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: u8,
    ) -> CfRef;
    fn CFStringGetCString(string: CfRef, buffer: *mut i8, length: isize, encoding: u32) -> u8;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberIsFloatType(number: CfRef) -> u8;
    fn CFNumberGetValue(number: CfRef, kind: isize, value: *mut c_void) -> u8;
}

/// Valid only for a Core Foundation Create/Copy result. Borrowed dictionary
/// values are used solely while the containing Owned is alive.
struct Owned(CfRef);

impl Owned {
    fn non_null(value: CfRef) -> Option<Self> {
        (!value.is_null()).then(|| Self(value))
    }

    fn string(input: &str) -> Result<Self, ProxyError> {
        // SAFETY: the byte pointer and explicit byte length describe valid UTF-8.
        Self::non_null(unsafe {
            CFStringCreateWithBytes(ptr::null(), input.as_ptr(), input.len() as isize, UTF8, 0)
        })
        .ok_or(ProxyError::Unsupported)
    }

    fn dictionary_value(&self, key: &str) -> Result<Option<CfRef>, ProxyError> {
        let key = Self::string(key)?;
        // SAFETY: self and key retain the two objects for the duration of both calls.
        unsafe {
            if CFGetTypeID(self.0) != CFDictionaryGetTypeID() {
                return Err(ProxyError::Unsupported);
            }
            let value = CFDictionaryGetValue(self.0, key.0);
            Ok((!value.is_null()).then_some(value))
        }
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: all constructors only accept owned, non-null Create/Copy references.
        unsafe { CFRelease(self.0) }
    }
}

fn string(dictionary: &Owned, key: &str) -> Result<Option<String>, ProxyError> {
    let Some(value) = dictionary.dictionary_value(key)? else {
        return Ok(None);
    };
    // Raw C strings are never used as paths; service IDs are separately validated.
    let mut bytes = [0_i8; 512];
    // SAFETY: value is retained by dictionary and buffer length is explicit.
    unsafe {
        if CFGetTypeID(value) != CFStringGetTypeID()
            || CFStringGetCString(value, bytes.as_mut_ptr(), bytes.len() as isize, UTF8) == 0
        {
            return Err(ProxyError::Unsupported);
        }
    }
    let bytes: Vec<_> = bytes
        .into_iter()
        .take_while(|b| *b != 0)
        .map(|b| b as u8)
        .collect();
    let decoded = String::from_utf8(bytes).map_err(|_| ProxyError::Unsupported)?;
    // SAFETY: value was verified to be a live CFString above. A C conversion
    // can stop at an interior NUL; never let that be mistaken for exact state.
    if decoded.encode_utf16().count() as isize != unsafe { CFStringGetLength(value) } {
        return Err(ProxyError::Unsupported);
    }
    Ok(Some(decoded))
}

fn number(dictionary: &Owned, key: &str) -> Result<Option<String>, ProxyError> {
    let Some(value) = dictionary.dictionary_value(key)? else {
        return Ok(None);
    };
    let mut output = 0_i64;
    // SAFETY: the borrowed value is alive and type checked before an i64 read.
    unsafe {
        if CFGetTypeID(value) != CFNumberGetTypeID()
            || CFNumberIsFloatType(value) != 0
            || CFNumberGetValue(value, NUMBER_I64, (&mut output as *mut i64).cast()) == 0
        {
            return Err(ProxyError::Unsupported);
        }
    }
    Ok(Some(output.to_string()))
}

fn primary(family: &str) -> Result<Option<String>, ProxyError> {
    let key = Owned::string(&format!("State:/Network/Global/{family}"))?;
    // SAFETY: NULL uses the shared default read-only dynamic store client.
    Owned::non_null(unsafe { SCDynamicStoreCopyValue(ptr::null(), key.0) })
        .map_or(Ok(None), |dict| string(&dict, "PrimaryService"))
}

fn observed_proxy() -> Result<(Option<String>, Snapshot), ProxyError> {
    let ipv4 = primary("IPv4")?;
    let ipv6 = primary("IPv6")?;
    let service = macos_policy::select_service(ipv4.as_deref(), ipv6.as_deref())
        .ok()
        .map(str::to_owned);
    // SAFETY: NULL uses the shared client; Copy returns an owned dictionary.
    let dict = Owned::non_null(unsafe { SCDynamicStoreCopyProxies(ptr::null()) })
        .ok_or(ProxyError::Unsupported)?;
    // Scoped and supplemental dictionaries can override global proxy state.
    // Do not advertise the preview on an ambiguous effective routing setup.
    #[cfg(feature = "macos-proxy-preview")]
    if dict.dictionary_value("__SCOPED__")?.is_some()
        || dict.dictionary_value("__SUPPLEMENTAL__")?.is_some()
    {
        return Err(ProxyError::Unsupported);
    }
    let observed = snapshot(&dict, service.as_deref())?;
    Ok((service, observed))
}

fn snapshot(dict: &Owned, service: Option<&str>) -> Result<Snapshot, ProxyError> {
    let mut fields = vec![service.map(str::to_owned)];
    for [enabled, host, port] in macos_policy::OWNED_KEYS {
        fields.push(number(dict, enabled)?);
        fields.push(string(dict, host)?);
        fields.push(number(dict, port)?);
    }
    for alternate in macos_policy::ALTERNATE_ENABLE_KEYS {
        fields.push(number(dict, alternate)?);
    }
    Ok(Snapshot(fields))
}

fn effective_is_paw(snapshot: &Snapshot, port: NonZeroU16) -> bool {
    let Some(Some(_)) = snapshot.0.first() else {
        return false;
    };
    let fields = &snapshot.0[1..];
    let manual_len = macos_policy::OWNED_KEYS.len() * 3;
    if fields.len() != manual_len + macos_policy::ALTERNATE_ENABLE_KEYS.len() {
        return false;
    }
    let (protocol, alternate) = fields.split_at(manual_len);
    let (protocols, remainder) = protocol.as_chunks::<3>();
    debug_assert!(remainder.is_empty());
    let expected = port.get().to_string();
    protocols.iter().all(|row| {
        row[0].as_deref() == Some("1")
            && row[1].as_deref() == Some("127.0.0.1")
            && row[2].as_deref() == Some(&expected)
    }) && alternate
        .iter()
        .all(|flag| matches!(flag.as_deref(), None | Some("0")))
}

#[cfg(test)]
#[test]
fn dynamic_store_can_be_probed_without_authorization_or_writes() {
    let result = observed_proxy();
    // A managed/filtered hosted environment may reject the read. It should
    // fail closed without crashing or requesting any authorization.
    match result {
        Ok((service, snapshot)) => {
            assert_eq!(snapshot.0.first(), Some(&service));
            let port = NonZeroU16::new(7890).unwrap();
            if service.is_none() {
                assert!(!effective_is_paw(&snapshot, port));
            }
        }
        Err(error) => assert!(matches!(error, ProxyError::Unsupported)),
    }
}

#[link(name = "SystemConfiguration", kind = "framework")]
unsafe extern "C" {
    fn SCPreferencesCreateWithAuthorization(
        allocator: CfRef,
        application: CfRef,
        file: CfRef,
        authorization: CfRef,
    ) -> CfRef;
    fn SCPreferencesLock(prefs: CfRef, wait: u8) -> u8;
    fn SCPreferencesUnlock(prefs: CfRef) -> u8;
    fn SCPreferencesPathGetValue(prefs: CfRef, path: CfRef) -> CfRef;
    fn SCPreferencesPathGetLink(prefs: CfRef, path: CfRef) -> CfRef;
    fn SCPreferencesPathSetValue(prefs: CfRef, path: CfRef, value: CfRef) -> u8;
    fn SCPreferencesCommitChanges(prefs: CfRef) -> u8;
    fn SCPreferencesApplyChanges(prefs: CfRef) -> u8;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRetain(value: CfRef) -> CfRef;
    fn CFDictionaryCreateMutableCopy(allocator: CfRef, capacity: isize, dict: CfRef) -> CfRef;
    fn CFDictionarySetValue(dict: CfRef, key: CfRef, value: CfRef);
    fn CFDictionaryRemoveValue(dict: CfRef, key: CfRef);
    fn CFNumberCreate(allocator: CfRef, kind: isize, value: *const c_void) -> CfRef;
}

struct LockedPreferences(Owned);

impl Drop for LockedPreferences {
    fn drop(&mut self) {
        // SAFETY: a successful nonblocking lock created this guard.
        unsafe { SCPreferencesUnlock(self.0.0) };
    }
}

fn proxy_dictionary(prefs: CfRef, service: &str) -> Result<(Owned, Owned), ProxyError> {
    // The policy validates the service ID before calling this function.
    let prefix = format!("/NetworkServices/{service}");
    let full_path = format!("{prefix}/Proxies");
    // PathGetValue may follow an internal plist link; reject that indirection
    // at each component so a proxy write cannot target a different service.
    for component in ["/NetworkServices", prefix.as_str(), full_path.as_str()] {
        let key = Owned::string(component)?;
        // SAFETY: lock and both references stay alive through the lookup.
        if !unsafe { SCPreferencesPathGetLink(prefs, key.0) }.is_null() {
            return Err(ProxyError::Conflict);
        }
    }
    let path = Owned::string(&full_path)?;
    // SAFETY: the preferences lock guards the lookup; retain the borrowed
    // dictionary before constructing a separately owned reference.
    let dictionary = unsafe {
        let value = SCPreferencesPathGetValue(prefs, path.0);
        if value.is_null() || CFGetTypeID(value) != CFDictionaryGetTypeID() {
            return Err(ProxyError::Unsupported);
        }
        Owned(CFRetain(value))
    };
    Ok((path, dictionary))
}

impl LockedPreferences {
    fn compare_and_write(&self, from: &Snapshot, to: &Snapshot) -> Result<(), ProxyError> {
        let ipv4 = primary("IPv4")?;
        let ipv6 = primary("IPv6")?;
        let current = macos_policy::select_service(ipv4.as_deref(), ipv6.as_deref()).ok();
        macos_policy::compare_and_replace(
            from,
            to,
            current,
            |service| {
                let (_, dictionary) = proxy_dictionary(self.0.0, service)?;
                snapshot(&dictionary, Some(service))
            },
            |service, replacement| {
                let (path, dictionary) = proxy_dictionary(self.0.0, service)?;
                // SAFETY: the original is a dictionary, and Copy returns ownership.
                let updated = Owned::non_null(unsafe {
                    CFDictionaryCreateMutableCopy(ptr::null(), 0, dictionary.0)
                })
                .ok_or(ProxyError::Unsupported)?;
                let manual = replacement
                    .0
                    .get(1..1 + macos_policy::OWNED_KEYS.len() * 3)
                    .ok_or(ProxyError::InvalidJournal)?;
                let (protocols, remainder) = manual.as_chunks::<3>();
                debug_assert!(remainder.is_empty());
                for (fields, keys) in protocols.iter().zip(macos_policy::OWNED_KEYS) {
                    for (i, (field, name)) in fields.iter().zip(keys).enumerate() {
                        let key = Owned::string(name)?;
                        if let Some(field) = field {
                            let value = if i == 1 {
                                Owned::string(field)?
                            } else {
                                let value = field
                                    .parse::<i64>()
                                    .map_err(|_| ProxyError::InvalidJournal)?;
                                // SAFETY: explicit i64 type and pointer valid through Create.
                                Owned::non_null(unsafe {
                                    CFNumberCreate(
                                        ptr::null(),
                                        NUMBER_I64,
                                        (&value as *const i64).cast(),
                                    )
                                })
                                .ok_or(ProxyError::Unsupported)?
                            };
                            // SAFETY: mutable copy and live CF objects; dictionary retains its entries.
                            unsafe { CFDictionarySetValue(updated.0, key.0, value.0) };
                        } else {
                            // SAFETY: mutable dictionary with a valid key.
                            unsafe { CFDictionaryRemoveValue(updated.0, key.0) };
                        }
                    }
                }
                // SAFETY: lock still held; install one replacement dictionary, not separate writes.
                unsafe {
                    if SCPreferencesPathSetValue(self.0.0, path.0, updated.0) == 0
                        || SCPreferencesCommitChanges(self.0.0) == 0
                        || SCPreferencesApplyChanges(self.0.0) == 0
                    {
                        return Err(ProxyError::Conflict);
                    }
                }
                Ok(())
            },
        )
    }
}

/// Use only with authorization obtained on a direct enable/recovery action.
/// This adapter is compiled by native tests but is not yet reachable from UI.
///
/// SAFETY: authorization must be a live Security.framework AuthorizationRef.
unsafe fn apply_authorized(
    authorization: CfRef,
    from: &Snapshot,
    to: &Snapshot,
) -> Result<(), ProxyError> {
    if authorization.is_null() {
        return Err(ProxyError::ConsentRequired);
    }
    let name = Owned::string("Meow Paw")?;
    // SAFETY: borrowed authorization is live per contract and name is owned.
    let prefs = Owned::non_null(unsafe {
        SCPreferencesCreateWithAuthorization(ptr::null(), name.0, ptr::null(), authorization)
    })
    .ok_or(ProxyError::ConsentRequired)?;
    // SAFETY: preferences session is owned; nonblocking lock avoids waiting on peers.
    if unsafe { SCPreferencesLock(prefs.0, 0) } == 0 {
        return Err(ProxyError::Busy);
    }
    LockedPreferences(prefs).compare_and_write(from, to)
}

#[cfg(test)]
#[test]
fn missing_authorization_cannot_reach_native_preferences() {
    let absent = Snapshot(Vec::new());
    // SAFETY: explicitly exercises the null guard before using any OS API.
    assert!(matches!(
        unsafe { apply_authorized(ptr::null(), &absent, &absent) },
        Err(ProxyError::ConsentRequired)
    ));
}

#[cfg(feature = "macos-proxy-preview")]
mod preview {
    use super::*;
    use crate::system_proxy::{Backend, macos_authorization::Authorization};
    use std::{cell::RefCell, thread, time::Duration};

    #[link(name = "SystemConfiguration", kind = "framework")]
    unsafe extern "C" {
        fn SCPreferencesCreate(allocator: CfRef, application: CfRef, file: CfRef) -> CfRef;
    }

    pub(in crate::system_proxy) struct Macos {
        authorization: RefCell<Option<Authorization>>,
    }

    impl Macos {
        pub(in crate::system_proxy) fn new() -> Self {
            Self {
                authorization: RefCell::new(None),
            }
        }
    }

    impl Backend for Macos {
        fn id(&self) -> &'static str {
            "macos-systemconfiguration-v1"
        }

        fn read(&self) -> Result<Snapshot, ProxyError> {
            let ipv4 = primary("IPv4")?;
            let ipv6 = primary("IPv6")?;
            let service = macos_policy::select_service(ipv4.as_deref(), ipv6.as_deref())?;
            let (_, observed) = observed_proxy()?;
            // Refuse VPN/PAC/scoped settings already controlling the effective
            // route, even if the selected service's saved dictionary is off.
            macos_policy::desired_snapshot(&observed, NonZeroU16::MIN)?;
            self.read_recorded(&Snapshot(vec![Some(service.to_owned())]))
        }

        fn read_recorded(&self, recorded: &Snapshot) -> Result<Snapshot, ProxyError> {
            let service = recorded
                .0
                .first()
                .and_then(Option::as_deref)
                .filter(|s| macos_policy::valid_service_id(s))
                .ok_or(ProxyError::InvalidJournal)?;
            let name = Owned::string("Meow Paw")?;
            // SAFETY: read-only session and valid CF app name. All writes use a
            // separately authorized session and recheck these values under lock.
            let prefs =
                Owned::non_null(unsafe { SCPreferencesCreate(ptr::null(), name.0, ptr::null()) })
                    .ok_or(ProxyError::Unsupported)?;
            let (_, proxies) = proxy_dictionary(prefs.0, service)?;
            snapshot(&proxies, Some(service))
        }

        fn is_effective(&self, expected: &Snapshot) -> Result<bool, ProxyError> {
            let (service, effective) = observed_proxy()?;
            let port = expected
                .0
                .get(3)
                .and_then(Option::as_deref)
                .and_then(|s| s.parse::<NonZeroU16>().ok())
                .ok_or(ProxyError::InvalidJournal)?;
            Ok(expected.0.first() == Some(&service) && effective_is_paw(&effective, port))
        }

        fn desired(&self, before: &Snapshot, port: NonZeroU16) -> Result<Snapshot, ProxyError> {
            macos_policy::desired_snapshot(before, port)
        }

        fn apply(&self, from: &Snapshot, to: &Snapshot) -> Result<(), ProxyError> {
            let lease = self.authorization.borrow();
            let auth = lease
                .as_ref()
                .ok_or(ProxyError::ConsentRequired)?
                .noninteractive()?;
            // SAFETY: the authorization remains owned by this serial worker
            // for the whole call; UI is the only interactive acquisition.
            unsafe { apply_authorized(auth, from, to) }?;
            let activating = to.0.first() == from.0.first() && to.0[1].as_deref() == Some("1");
            if activating {
                // configd notification is asynchronous; don't claim success
                // until its distinct effective store reports the same state.
                for _ in 0..12 {
                    if self.is_effective(to)? {
                        return Ok(());
                    }
                    thread::sleep(Duration::from_millis(25));
                }
                return Err(ProxyError::Conflict);
            }
            Ok(())
        }

        fn install_authorization(&self, authorization: Authorization) {
            self.authorization.replace(Some(authorization));
        }

        fn clear_authorization(&self) {
            self.authorization.replace(None);
        }
    }
}

#[cfg(feature = "macos-proxy-preview")]
pub(super) use preview::Macos;
