//! The few Windows calls the standard library does not cover.
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use rustera_core::vault::Protector;

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(window: isize, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

pub fn error_box(text: &str) {
    const ICON_ERROR: u32 = 0x10;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(text), wide("RUSTERA Browser"));
    // SAFETY: both buffers are NUL terminated and outlive the call.
    unsafe {
        MessageBoxW(0, text.as_ptr(), caption.as_ptr(), ICON_ERROR);
    }
}

/// Holds the profile exclusively so two processes never overwrite its files.
pub fn lock_profile(dir: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(dir.join("profile.lock"))
}

#[repr(C)]
struct Blob {
    len: u32,
    data: *mut u8,
}

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        input: *const Blob,
        description: *const u16,
        entropy: *const Blob,
        reserved: *const c_void,
        prompt: *const c_void,
        flags: u32,
        output: *mut Blob,
    ) -> i32;
    fn CryptUnprotectData(
        input: *const Blob,
        description: *mut *mut u16,
        entropy: *const Blob,
        reserved: *const c_void,
        prompt: *const c_void,
        flags: u32,
        output: *mut Blob,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

/// Windows Data Protection: keys belong to the signed in user account.
pub struct Dpapi;

impl Dpapi {
    fn call(data: &[u8], secret: &[u8], protect: bool) -> Result<Vec<u8>, String> {
        const UI_FORBIDDEN: u32 = 1;
        let blob = |bytes: &[u8]| -> Result<Blob, String> {
            Ok(Blob {
                len: u32::try_from(bytes.len()).map_err(|_| "too large".to_string())?,
                // The API reads but never writes the input buffers.
                data: bytes.as_ptr().cast_mut(),
            })
        };
        let input = blob(data)?;
        let entropy = blob(secret)?;
        let mut output = Blob {
            len: 0,
            data: std::ptr::null_mut(),
        };
        // SAFETY: input blobs point at live slices; the output is allocated by
        // the system, copied once and released with LocalFree.
        unsafe {
            let ok = if protect {
                CryptProtectData(
                    &input,
                    std::ptr::null(),
                    &entropy,
                    std::ptr::null(),
                    std::ptr::null(),
                    UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    std::ptr::null_mut(),
                    &entropy,
                    std::ptr::null(),
                    std::ptr::null(),
                    UI_FORBIDDEN,
                    &mut output,
                )
            };
            if ok == 0 || output.data.is_null() {
                return Err(format!("DPAPI: {}", std::io::Error::last_os_error()));
            }
            let result = std::slice::from_raw_parts(output.data, output.len as usize).to_vec();
            LocalFree(output.data.cast());
            Ok(result)
        }
    }
}

impl Protector for Dpapi {
    fn protect(&self, data: &[u8], secret: &[u8]) -> Result<Vec<u8>, String> {
        Dpapi::call(data, secret, true)
    }
    fn unprotect(&self, data: &[u8], secret: &[u8]) -> Result<Vec<u8>, String> {
        Dpapi::call(data, secret, false)
    }
}
