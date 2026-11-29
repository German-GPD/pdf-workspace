//! Framework-independent PDF Workspace core.
//!
//! This crate is designed to be reused by desktop adapters. The current Tauri
//! application calls its Rust API directly; the C ABI below is the planned
//! integration boundary for a future C# / WebView2 host.

pub mod workspace;

use serde::Serialize;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn json_response<T: Serialize>(result: Result<T, String>) -> *mut c_char {
    let payload = match result {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }),
        Err(error) => serde_json::json!({ "ok": false, "error": error }),
    };

    let serialized = serde_json::to_string(&payload)
        .unwrap_or_else(|_| r#"{"ok":false,"error":"Could not serialize core response"}"#.to_string());

    CString::new(serialized)
        .expect("serialized JSON must not contain a literal NUL byte")
        .into_raw()
}

/// Returns the core crate version as an owned UTF-8 C string.
/// The caller must release the returned pointer with pdf_workspace_core_string_free.
#[no_mangle]
pub extern "C" fn pdf_workspace_core_version() -> *mut c_char {
    CString::new(env!("CARGO_PKG_VERSION"))
        .expect("package version must not contain NUL")
        .into_raw()
}

/// Initializes the core-owned workspace directories and returns a JSON response.
///
/// root must point to a valid, NUL-terminated UTF-8 string for the duration of this call.
/// The returned JSON string is owned by the core and must be released with
/// pdf_workspace_core_string_free.
///
/// JSON success shape: { "ok": true, "data": { ...workspace info... } }.
/// JSON error shape: { "ok": false, "error": "..." }.
///
/// # Safety
/// root must be null or a readable pointer to a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_initialize_workspace_json(
    root: *const c_char,
) -> *mut c_char {
    if root.is_null() {
        return json_response::<serde_json::Value>(Err(
            "Workspace root pointer must not be null".to_string(),
        ));
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the caller contract requires a valid NUL-terminated pointer.
        let root = unsafe { CStr::from_ptr(root) };
        let root = root
            .to_str()
            .map_err(|error| format!("Workspace root must be UTF-8: {error}"))?;

        workspace::initialize(root.into())
    }));

    match outcome {
        Ok(result) => json_response(result),
        Err(_) => json_response::<serde_json::Value>(Err(
            "The PDF Workspace core encountered an unexpected panic".to_string(),
        )),
    }
}

/// Frees a string returned by this crate's C ABI functions.
///
/// # Safety
/// value must be null or a pointer previously returned by this crate and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_string_free(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: ownership of this pointer is transferred back to the core by the caller.
        drop(unsafe { CString::from_raw(value) });
    }
}
