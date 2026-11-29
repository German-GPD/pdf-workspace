//! Framework-independent Rust core for PDF Workspace.
//!
//! The crate owns local persistence, domain rules, migrations and the native
//! integration surface. Desktop shells should remain thin adapters over Core.

pub mod annotations;
pub mod core;
pub mod database;
pub mod documents;
pub mod error;
pub mod ffi;
pub mod library;
pub mod notes;
pub mod models;
pub mod settings;
pub mod workspace;

pub use core::Core;
pub use error::{CoreError, CoreResult};

/// Major version of the JSON action and native C ABI contract.
pub const API_VERSION: u32 = 1;

#[no_mangle]
pub extern "C" fn pdf_workspace_core_api_version() -> u32 {
    API_VERSION
}

use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .min(i64::MAX as u64) as i64
}

/// Returns the core crate version as an owned UTF-8 C string.
/// Release it with pdf_workspace_core_string_free.
#[no_mangle]
pub extern "C" fn pdf_workspace_core_version() -> *mut std::os::raw::c_char {
    std::ffi::CString::new(env!("CARGO_PKG_VERSION"))
        .expect("package version must not contain NUL")
        .into_raw()
}

/// Opens the workspace, initializes SQLite and applies all pending migrations.
/// Returns workspace metadata as a JSON response string.
///
/// # Safety
/// root must be null or a valid NUL-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_initialize_workspace_json(
    root: *const std::os::raw::c_char,
) -> *mut std::os::raw::c_char {
    if root.is_null() {
        return ffi::response_error("Workspace root pointer must not be null");
    }

    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: caller contract requires a valid NUL-terminated pointer.
        let root = unsafe { std::ffi::CStr::from_ptr(root) };
        let root = root.to_str().map_err(|error| format!("Workspace root must be UTF-8: {error}"))?;
        let core = Core::open(root).map_err(|error| error.to_string())?;
        let info = core.workspace_info().map_err(|error| error.to_string())?;
        serde_json::to_value(info).map_err(|error| error.to_string())
    }));

    match outcome {
        Ok(result) => ffi::response_value(result),
        Err(_) => ffi::response_error("The PDF Workspace core encountered an unexpected panic"),
    }
}
