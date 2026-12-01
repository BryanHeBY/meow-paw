//! Read-only System Configuration probes. These cover the native type and
//! ownership boundaries independently of eventual authorized writes.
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
    fn CFStringCreateWithBytes(
        allocator: CfRef,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: u8,
    ) -> CfRef;
    fn CFStringGetCString(string: CfRef, buffer: *mut i8, length: isize, encoding: u32) -> u8;
    fn CFNumberGetTypeID() -> usize;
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
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| ProxyError::Unsupported)
}

fn number(dictionary: &Owned, key: &str) -> Result<Option<String>, ProxyError> {
    let Some(value) = dictionary.dictionary_value(key)? else {
        return Ok(None);
    };
    let mut output = 0_i64;
    // SAFETY: the borrowed value is alive and type checked before an i64 read.
    unsafe {
        if CFGetTypeID(value) != CFNumberGetTypeID()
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
    let mut fields = vec![service.clone()];
    for [enabled, host, port] in macos_policy::OWNED_KEYS {
        fields.push(number(&dict, enabled)?);
        fields.push(string(&dict, host)?);
        fields.push(number(&dict, port)?);
    }
    for alternate in macos_policy::ALTERNATE_ENABLE_KEYS {
        fields.push(number(&dict, alternate)?);
    }
    Ok((service, Snapshot(fields)))
}

fn effective_is_paw(snapshot: &Snapshot, port: NonZeroU16) -> bool {
    let Some(Some(_)) = snapshot.0.first() else {
        return false;
    };
    let fields = &snapshot.0[1..];
    let (protocol, alternate) = fields.split_at(macos_policy::OWNED_KEYS.len() * 3);
    let expected = port.get().to_string();
    protocol.chunks_exact(3).all(|row| {
        row[0].as_deref() == Some("1")
            && row[1].as_deref() == Some("127.0.0.1")
            && row[2].as_deref() == Some(&expected)
    }) && alternate
        .iter()
        .all(|flag| matches!(flag.as_deref(), None | Some("0")))
}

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
