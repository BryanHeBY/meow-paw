//! Authorization Services wrapper for explicitly requested macOS proxy changes.
//! The OS reference is never logged, serialized, cloned or stored in a journal.
use super::{Consent, ProxyError};
use std::{
    ffi::{c_char, c_void},
    ptr::{self, NonNull},
};

const RIGHT: &std::ffi::CStr = c"system.services.systemconfiguration.network";
const INTERACTION_ALLOWED: u32 = 1 << 0;
const EXTEND_RIGHTS: u32 = 1 << 1;
const PREAUTHORIZE: u32 = 1 << 4;

#[repr(C)]
struct Item {
    name: *const c_char,
    value_length: usize,
    value: *mut c_void,
    flags: u32,
}

#[repr(C)]
struct Items {
    count: u32,
    items: *mut Item,
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn AuthorizationCreate(
        rights: *const Items,
        env: *const Items,
        flags: u32,
        result: *mut *mut c_void,
    ) -> i32;
    fn AuthorizationCopyRights(
        auth: *mut c_void,
        rights: *const Items,
        env: *const Items,
        flags: u32,
        granted: *mut *mut Items,
    ) -> i32;
    fn AuthorizationFree(auth: *mut c_void, flags: u32) -> i32;
}

unsafe extern "C" {
    fn pthread_main_np() -> i32;
}

pub(crate) struct Authorization(NonNull<c_void>);

// SAFETY: Ownership moves once from the AppKit click handler to the serial
// settings worker. There is no shared access, and only the main-thread
// constructor can use interaction-allowed flags.
unsafe impl Send for Authorization {}

impl Authorization {
    pub(crate) fn request(consent: Consent) -> Result<Self, ProxyError> {
        // Never create an authorization session for startup/refresh or on
        // a detached settings worker where no visible action owns the prompt.
        if consent != Consent::GrantedByUser || unsafe { pthread_main_np() } != 1 {
            return Err(ProxyError::ConsentRequired);
        }
        let mut raw = ptr::null_mut();
        let mut right = network_right();
        let rights = Items {
            count: 1,
            items: &mut right,
        };
        // SAFETY: valid C ABI structures and pointers live for the call; OS owns prompt.
        let status = unsafe {
            AuthorizationCreate(
                &rights,
                ptr::null(),
                INTERACTION_ALLOWED | EXTEND_RIGHTS | PREAUTHORIZE,
                &mut raw,
            )
        };
        let handle = NonNull::new(raw).map(Self);
        super::macos_policy::authorization_result(status)?;
        handle.ok_or(ProxyError::AuthorizationDenied)
    }

    /// Verify that the prior grant still exists. Never extend or reprompt on
    /// the worker. The user can explicitly retry recovery when it has expired.
    pub(super) fn noninteractive(&self) -> Result<*const c_void, ProxyError> {
        let mut right = network_right();
        let rights = Items {
            count: 1,
            items: &mut right,
        };
        // SAFETY: all pointers live for the synchronous check. No output allocation.
        let status = unsafe {
            AuthorizationCopyRights(self.0.as_ptr(), &rights, ptr::null(), 0, ptr::null_mut())
        };
        super::macos_policy::authorization_result(status)?;
        Ok(self.0.as_ptr())
    }
}

impl Drop for Authorization {
    fn drop(&mut self) {
        // SAFETY: single owner of a live Authorization Services reference.
        unsafe { AuthorizationFree(self.0.as_ptr(), 0) };
    }
}

fn network_right() -> Item {
    Item {
        name: RIGHT.as_ptr(),
        value_length: 0,
        value: ptr::null_mut(),
        flags: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denied_consent_does_not_create_a_native_session() {
        assert!(matches!(
            Authorization::request(Consent::NotGranted),
            Err(ProxyError::ConsentRequired)
        ));
    }

    #[test]
    fn granted_flag_on_background_thread_cannot_prompt_or_dispatch() {
        let rejected = std::thread::spawn(|| {
            matches!(
                Authorization::request(Consent::GrantedByUser),
                Err(ProxyError::ConsentRequired)
            )
        })
        .join()
        .unwrap();
        assert!(rejected);
    }
}
