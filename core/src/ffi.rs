use serde::Serialize;
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::core::Core;

pub(crate) fn response_value<T: Serialize>(result: Result<T, String>) -> *mut c_char {
    let payload = match result {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(error) => json!({ "ok": false, "error": error }),
    };
    let serialized = serde_json::to_string(&payload)
        .unwrap_or_else(|_| r#"{"ok":false,"error":"Could not serialize core response"}"#.to_string());
    CString::new(serialized)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"Invalid response string"}"#).unwrap())
        .into_raw()
}

pub(crate) fn response_error(error: &str) -> *mut c_char {
    response_value::<Value>(Err(error.to_string()))
}

fn to_json<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

fn required<'a>(payload: &'a Value, key: &str) -> Result<&'a Value, String> {
    payload.get(key).ok_or_else(|| format!("Missing required field '{key}'"))
}

fn string(payload: &Value, key: &str) -> Result<String, String> {
    required(payload, key)?.as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("Field '{key}' must be a string"))
}

fn optional_string(payload: &Value, key: &str) -> Result<Option<String>, String> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_str().map(|value| Some(value.to_owned()))
            .ok_or_else(|| format!("Field '{key}' must be a string or null")),
    }
}

fn number_u32(payload: &Value, key: &str, default: Option<u32>) -> Result<u32, String> {
    match payload.get(key) {
        None => default.ok_or_else(|| format!("Missing required field '{key}'")),
        Some(value) => value.as_u64().and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| format!("Field '{key}' must be a non-negative 32-bit integer")),
    }
}

fn dispatch(core: &Core, request: Value) -> Result<Value, String> {
    let action = string(&request, "action")?;
    let payload = request.get("payload").cloned().unwrap_or_else(|| json!({}));

    let result = match action.as_str() {
        "workspace.info" => serde_json::to_value(core.workspace_info().map_err(|e| e.to_string())?),
        "database.integrityCheck" => serde_json::to_value(core.integrity_check().map_err(|e| e.to_string())?),
        "documents.register" => serde_json::to_value(core.register_document(
            &string(&payload, "path")?,
            &string(&payload, "fileName")?,
            payload.get("fileSize").and_then(Value::as_u64),
            payload.get("pageCount").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()),
        ).map_err(|e| e.to_string())?),
        "documents.get" => serde_json::to_value(core.get_document(&string(&payload, "id")?).map_err(|e| e.to_string())?),
        "documents.list" => serde_json::to_value(core.list_documents(
            optional_string(&payload, "query")?.as_deref(),
            payload.get("favoritesOnly").and_then(Value::as_bool).unwrap_or(false),
        ).map_err(|e| e.to_string())?),
        "documents.open" => serde_json::to_value(core.mark_document_opened(
            &string(&payload, "id")?,
            number_u32(&payload, "page", Some(1))?,
            payload.get("zoom").and_then(Value::as_f64).unwrap_or(1.0),
        ).map_err(|e| e.to_string())?),
        "documents.setFavorite" => serde_json::to_value(core.set_document_favorite(
            &string(&payload, "id")?,
            required(&payload, "favorite")?.as_bool().ok_or("Field 'favorite' must be a boolean")?,
        ).map_err(|e| e.to_string())?),
        "documents.remove" => {
            core.remove_document(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "documents.recent" => serde_json::to_value(core.list_recent_documents(
            number_u32(&payload, "limit", Some(50))?,
        ).map_err(|e| e.to_string())?),
        "library.createCollection" => serde_json::to_value(core.create_collection(
            &string(&payload, "name")?,
            optional_string(&payload, "description")?.as_deref(),
        ).map_err(|e| e.to_string())?),
        "library.listCollections" => serde_json::to_value(core.list_collections().map_err(|e| e.to_string())?),
        "library.addDocument" => {
            core.add_document_to_collection(
                &string(&payload, "collectionId")?,
                &string(&payload, "documentId")?,
            ).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "library.removeDocument" => {
            core.remove_document_from_collection(
                &string(&payload, "collectionId")?,
                &string(&payload, "documentId")?,
            ).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "library.deleteCollection" => {
            core.delete_collection(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "annotations.save" => serde_json::to_value(core.save_annotation(
            &string(&payload, "documentId")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "kind")?,
            required(&payload, "payload")?,
        ).map_err(|e| e.to_string())?),
        "annotations.list" => serde_json::to_value(core.list_annotations(
            &string(&payload, "documentId")?,
            payload.get("page").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()),
        ).map_err(|e| e.to_string())?),
        "annotations.delete" => {
            core.delete_annotation(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "bookmarks.add" => serde_json::to_value(core.add_bookmark(
            &string(&payload, "documentId")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "label")?,
        ).map_err(|e| e.to_string())?),
        "bookmarks.list" => serde_json::to_value(core.list_bookmarks(
            &string(&payload, "documentId")?,
        ).map_err(|e| e.to_string())?),
        "bookmarks.delete" => {
            core.delete_bookmark(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "settings.set" => serde_json::to_value(core.set_setting(
            &string(&payload, "key")?,
            required(&payload, "value")?,
        ).map_err(|e| e.to_string())?),
        "settings.get" => serde_json::to_value(core.get_setting(
            &string(&payload, "key")?,
        ).map_err(|e| e.to_string())?),
        "settings.list" => serde_json::to_value(core.list_settings().map_err(|e| e.to_string())?),
        "settings.remove" => {
            core.remove_setting(&string(&payload, "key")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        _ => Err(format!("Unknown core action '{action}'")),
    }?;

    Ok(result)
}

/// Executes one JSON request against the local core database.
///
/// Request format: {"action":"documents.list","payload":{"query":"report"}}.
/// The returned JSON string is owned by the core and must be released with
/// pdf_workspace_core_string_free.
///
/// # Safety
/// Both pointers must reference valid NUL-terminated UTF-8 strings for this call.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_execute_json(
    root: *const c_char,
    request_json: *const c_char,
) -> *mut c_char {
    if root.is_null() || request_json.is_null() {
        return response_value::<Value>(Err("Root and request pointers must not be null".into()));
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: caller guarantees both pointers are valid C strings.
        let root = unsafe { CStr::from_ptr(root) }.to_str()
            .map_err(|error| format!("Workspace root must be UTF-8: {error}"))?;
        // SAFETY: caller guarantees both pointers are valid C strings.
        let request = unsafe { CStr::from_ptr(request_json) }.to_str()
            .map_err(|error| format!("Request JSON must be UTF-8: {error}"))?;
        let request: Value = serde_json::from_str(request).map_err(|error| format!("Invalid request JSON: {error}"))?;
        let core = Core::open(root).map_err(|error| error.to_string())?;
        dispatch(&core, request)
    }));

    match outcome {
        Ok(result) => response_value(result),
        Err(_) => response_value::<Value>(Err("The PDF Workspace core encountered an unexpected panic".into())),
    }
}

/// Frees a string returned by any PDF Workspace Core C ABI function.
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
