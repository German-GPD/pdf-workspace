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

fn optional_u32(payload: &Value, key: &str) -> Result<Option<u32>, String> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .map(Some)
            .ok_or_else(|| format!("Field '{key}' must be null or a non-negative 32-bit integer")),
    }
}

fn optional_u64(payload: &Value, key: &str) -> Result<Option<u64>, String> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_u64()
            .map(Some)
            .ok_or_else(|| format!("Field '{key}' must be null or a non-negative integer")),
    }
}

fn optional_f64(payload: &Value, key: &str, default: Option<f64>) -> Result<f64, String> {
    match payload.get(key) {
        None | Some(Value::Null) => default.ok_or_else(|| format!("Missing required field '{key}'")),
        Some(value) => value.as_f64()
            .ok_or_else(|| format!("Field '{key}' must be a number")),
    }
}

fn optional_bool(payload: &Value, key: &str, default: bool) -> Result<bool, String> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value.as_bool()
            .ok_or_else(|| format!("Field '{key}' must be a boolean")),
    }
}

pub fn execute(core: &Core, request: Value) -> Result<Value, String> {
    match catch_unwind(AssertUnwindSafe(|| execute_inner(core, request))) {
        Ok(result) => result,
        Err(_) => Err("The PDF Workspace core encountered an unexpected panic".into()),
    }
}

fn execute_inner(core: &Core, request: Value) -> Result<Value, String> {
    let action = string(&request, "action")?;
    let payload = request.get("payload").cloned().unwrap_or_else(|| json!({}));

    let result = match action.as_str() {
        "core.apiVersion" => to_json(crate::API_VERSION),
        "workspace.info" => to_json(core.workspace_info().map_err(|e| e.to_string())?),
        "migration.importLegacy" => to_json(core.import_legacy_data(&payload).map_err(|e| e.to_string())?),
        "database.integrityCheck" => to_json(core.integrity_check().map_err(|e| e.to_string())?),
        "backup.create" => to_json(core.create_backup().map_err(|e| e.to_string())?),
        "backup.verify" => to_json(core.verify_backup(&string(&payload, "path")?).map_err(|e| e.to_string())?),
        "backup.restore" => to_json(core.restore_backup(&string(&payload, "path")?).map_err(|e| e.to_string())?),
        "backup.prune" => to_json(core.prune_backups(
            number_u32(&payload, "keepLatest", Some(10))? as usize,
        ).map_err(|e| e.to_string())?),
        "documents.register" => to_json(core.register_document(
            &string(&payload, "path")?,
            &string(&payload, "fileName")?,
            optional_u64(&payload, "fileSize")?,
            optional_u32(&payload, "pageCount")?,
        ).map_err(|e| e.to_string())?),
        "documents.get" => to_json(core.get_document(&string(&payload, "id")?).map_err(|e| e.to_string())?),
        "documents.checkAvailability" => to_json(core.check_document_availability().map_err(|e| e.to_string())?),
        "documents.fingerprint" => to_json(core.fingerprint_document(
            &string(&payload, "id")?,
        ).map_err(|e| e.to_string())?),
        "documents.findDuplicates" => to_json(core.find_duplicate_documents(
            &string(&payload, "id")?,
        ).map_err(|e| e.to_string())?),
        "documents.list" => to_json(core.list_documents(
            optional_string(&payload, "query")?.as_deref(),
            optional_bool(&payload, "favoritesOnly", false)?,
        ).map_err(|e| e.to_string())?),
        "documents.open" => to_json(core.mark_document_opened(
            &string(&payload, "id")?,
            number_u32(&payload, "page", Some(1))?,
            optional_f64(&payload, "zoom", Some(1.0))?,
        ).map_err(|e| e.to_string())?),
        "library.removeManagedPdf" => {
            core.remove_managed_pdf(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "library.importPdf" => to_json(core.import_pdf_into_library(
            &string(&payload, "path")?,
            optional_u32(&payload, "pageCount")?,
        ).map_err(|e| e.to_string())?),
        "library.listDocuments" => to_json(core.list_library_documents(
            optional_string(&payload, "query")?.as_deref(),
        ).map_err(|e| e.to_string())?),
        "library.setDocumentMembership" => to_json(core.set_document_in_library(
            &string(&payload, "id")?,
            required(&payload, "inLibrary")?.as_bool().ok_or("Field 'inLibrary' must be a boolean")?,
        ).map_err(|e| e.to_string())?),
        "documents.relocate" => to_json(core.relocate_document(
            &string(&payload, "id")?,
            &string(&payload, "newPath")?,
            &string(&payload, "newFileName")?,
        ).map_err(|e| e.to_string())?),
        "documents.clearRecent" => {
            core.clear_recent_documents().map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "documents.setFavorite" => to_json(core.set_document_favorite(
            &string(&payload, "id")?,
            required(&payload, "favorite")?.as_bool().ok_or("Field 'favorite' must be a boolean")?,
        ).map_err(|e| e.to_string())?),
        "documents.remove" => {
            core.remove_document(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "documents.updatePosition" => to_json(core.update_reading_position(
            &string(&payload, "id")?,
            number_u32(&payload, "page", None)?,
            optional_f64(&payload, "zoom", None)?,
        ).map_err(|e| e.to_string())?),
        "documents.recent" => to_json(core.list_recent_documents(
            number_u32(&payload, "limit", Some(50))?,
        ).map_err(|e| e.to_string())?),
        "library.createCollection" => to_json(core.create_collection(
            &string(&payload, "name")?,
            optional_string(&payload, "description")?.as_deref(),
        ).map_err(|e| e.to_string())?),
        "library.listCollections" => to_json(core.list_collections().map_err(|e| e.to_string())?),
        "library.updateCollection" => to_json(core.update_collection(
            &string(&payload, "id")?,
            &string(&payload, "name")?,
            optional_string(&payload, "description")?.as_deref(),
        ).map_err(|e| e.to_string())?),
        "library.listCollectionDocuments" => to_json(core.list_collection_documents(
            &string(&payload, "collectionId")?,
        ).map_err(|e| e.to_string())?),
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
        "annotations.save" => to_json(core.save_annotation(
            &string(&payload, "documentId")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "kind")?,
            required(&payload, "payload")?,
        ).map_err(|e| e.to_string())?),
        "annotations.replace" => {
            let items: Vec<crate::models::AnnotationInput> = serde_json::from_value(
                required(&payload, "items")?.clone()
            ).map_err(|error| format!("Invalid annotation items: {error}"))?;
            to_json(core.replace_annotations(
                &string(&payload, "documentId")?,
                &items,
            ).map_err(|e| e.to_string())?)
        },
        "annotations.list" => to_json(core.list_annotations(
            &string(&payload, "documentId")?,
            optional_u32(&payload, "page")?,
        ).map_err(|e| e.to_string())?),
        "annotations.update" => to_json(core.update_annotation(
            &string(&payload, "id")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "kind")?,
            required(&payload, "payload")?,
        ).map_err(|e| e.to_string())?),
        "annotations.delete" => {
            core.delete_annotation(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "notes.create" => to_json(core.create_note(
            &string(&payload, "documentId")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "title")?,
            &string(&payload, "content")?,
        ).map_err(|e| e.to_string())?),
        "notes.update" => to_json(core.update_note(
            &string(&payload, "id")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "title")?,
            &string(&payload, "content")?,
        ).map_err(|e| e.to_string())?),
        "notes.get" => to_json(core.get_note(
            &string(&payload, "id")?,
        ).map_err(|e| e.to_string())?),
        "notes.list" => to_json(core.list_notes(
            &string(&payload, "documentId")?,
        ).map_err(|e| e.to_string())?),
        "notes.delete" => {
            core.delete_note(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "bookmarks.add" => to_json(core.add_bookmark(
            &string(&payload, "documentId")?,
            number_u32(&payload, "page", None)?,
            &string(&payload, "label")?,
        ).map_err(|e| e.to_string())?),
        "bookmarks.list" => to_json(core.list_bookmarks(
            &string(&payload, "documentId")?,
        ).map_err(|e| e.to_string())?),
        "bookmarks.delete" => {
            core.delete_bookmark(&string(&payload, "id")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        "settings.set" => to_json(core.set_setting(
            &string(&payload, "key")?,
            required(&payload, "value")?,
        ).map_err(|e| e.to_string())?),
        "settings.get" => to_json(core.get_setting(
            &string(&payload, "key")?,
        ).map_err(|e| e.to_string())?),
        "settings.list" => to_json(core.list_settings().map_err(|e| e.to_string())?),
        "settings.remove" => {
            core.remove_setting(&string(&payload, "key")?).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        },
        _ => Err(format!("Unknown core action '{action}'")),
    }?;

    Ok(result)
}

/// Opaque, reusable native handle to an initialized core instance.
pub struct PdfWorkspaceCoreHandle {
    core: Core,
}

/// Creates a reusable core instance for a native host.
///
/// On success, writes a non-null handle to out_handle and returns an OK JSON envelope.
/// On failure, writes null and returns an error JSON envelope. The response string
/// must be freed with pdf_workspace_core_string_free.
///
/// # Safety
/// root must be a valid NUL-terminated UTF-8 string. out_handle must be a valid,
/// writable pointer to a PdfWorkspaceCoreHandle pointer.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_create(
    root: *const c_char,
    out_handle: *mut *mut PdfWorkspaceCoreHandle,
) -> *mut c_char {
    if root.is_null() || out_handle.is_null() {
        return response_error("Root and output-handle pointers must not be null");
    }
    // SAFETY: caller provides a writable out parameter.
    unsafe { *out_handle = std::ptr::null_mut(); }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: caller contract requires a valid NUL-terminated root pointer.
        let root = unsafe { CStr::from_ptr(root) }.to_str()
            .map_err(|error| format!("Workspace root must be UTF-8: {error}"))?;
        let core = Core::open(root).map_err(|error| error.to_string())?;
        Ok::<Core, String>(core)
    }));

    match outcome {
        Ok(Ok(core)) => {
            // SAFETY: out_handle was checked and is writable by caller contract.
            unsafe { *out_handle = Box::into_raw(Box::new(PdfWorkspaceCoreHandle { core })); }
            response_value(Ok(true))
        }
        Ok(Err(error)) => response_error(&error),
        Err(_) => response_error("The PDF Workspace core encountered an unexpected panic"),
    }
}

/// Executes a JSON request using an already initialized native core handle.
///
/// The returned string must be released with pdf_workspace_core_string_free.
///
/// # Safety
/// handle must be a live handle returned by pdf_workspace_core_create and must not
/// be concurrently destroyed. request_json must be a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_execute_handle_json(
    handle: *mut PdfWorkspaceCoreHandle,
    request_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() || request_json.is_null() {
        return response_error("Core handle and request pointers must not be null");
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: caller guarantees a live handle and a valid request C string.
        let handle = unsafe { &*handle };
        let request = unsafe { CStr::from_ptr(request_json) }.to_str()
            .map_err(|error| format!("Request JSON must be UTF-8: {error}"))?;
        let request: Value = serde_json::from_str(request)
            .map_err(|error| format!("Invalid request JSON: {error}"))?;
        execute(&handle.core, request)
    }));

    match outcome {
        Ok(result) => response_value(result),
        Err(_) => response_error("The PDF Workspace core encountered an unexpected panic"),
    }
}

/// Destroys a reusable native core handle and closes its database connection.
///
/// # Safety
/// handle must be null or a live handle returned by pdf_workspace_core_create.
/// It must not be used or destroyed again after this call.
#[no_mangle]
pub unsafe extern "C" fn pdf_workspace_core_destroy(handle: *mut PdfWorkspaceCoreHandle) {
    if !handle.is_null() {
        // SAFETY: ownership of the Box was transferred to the caller at create time.
        drop(unsafe { Box::from_raw(handle) });
    }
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
        execute(&core, request)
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


#[cfg(test)]
mod tests {
    use super::execute;
    use crate::Core;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn reusable_c_abi_handle_round_trips_json_and_releases_owned_strings() {
        use super::{
            pdf_workspace_core_create,
            pdf_workspace_core_destroy,
            pdf_workspace_core_execute_handle_json,
            pdf_workspace_core_string_free,
        };
        use std::ffi::{CStr, CString};

        let root = std::env::temp_dir().join(format!("pdf-workspace-c-abi-{}", Uuid::new_v4()));
        let root_string = CString::new(root.to_string_lossy().as_bytes()).unwrap();
        let request = CString::new(r#"{"action":"core.apiVersion"}"#).unwrap();
        let mut handle = std::ptr::null_mut();

        unsafe {
            let created = pdf_workspace_core_create(root_string.as_ptr(), &mut handle);
            assert!(!created.is_null());
            let created_json: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(created).to_str().unwrap()).unwrap();
            pdf_workspace_core_string_free(created);
            assert_eq!(created_json.get("ok").and_then(serde_json::Value::as_bool), Some(true));
            assert!(!handle.is_null());

            let response = pdf_workspace_core_execute_handle_json(handle, request.as_ptr());
            assert!(!response.is_null());
            let response_json: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(response).to_str().unwrap()).unwrap();
            pdf_workspace_core_string_free(response);
            assert_eq!(
                response_json.pointer("/data").and_then(serde_json::Value::as_u64),
                Some(1)
            );

            pdf_workspace_core_destroy(handle);
        }

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn json_dispatcher_exposes_document_workflows_and_rejects_unknown_actions() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-ffi-{}", Uuid::new_v4()));
        let core = Core::open(&root).expect("core should initialize");

        let api_version = execute(&core, json!({"action":"core.apiVersion"})).unwrap();
        assert_eq!(api_version.as_u64(), Some(1));

        let document = execute(&core, json!({
            "action":"documents.register",
            "payload":{"path":"dispatch.pdf","fileName":"dispatch.pdf","pageCount":3}
        })).expect("document registration should succeed");
        let id = document.get("id").and_then(serde_json::Value::as_str).unwrap();

        let opened = execute(&core, json!({
            "action":"documents.open",
            "payload":{"id":id,"page":2,"zoom":1.5}
        })).expect("document open should succeed");
        assert_eq!(opened.get("lastPage").and_then(serde_json::Value::as_u64), Some(2));

        let first_path = root.join("first.pdf");
        let second_path = root.join("second.pdf");
        std::fs::write(&first_path, b"%PDF-1.7\\nffi duplicate fixture").unwrap();
        std::fs::write(&second_path, b"%PDF-1.7\\nffi duplicate fixture").unwrap();
        let first = execute(&core, json!({
            "action":"documents.register",
            "payload":{"path":first_path.to_str().unwrap(),"fileName":"first.pdf"}
        })).unwrap();
        let second = execute(&core, json!({
            "action":"documents.register",
            "payload":{"path":second_path.to_str().unwrap(),"fileName":"second.pdf"}
        })).unwrap();
        let first_id = first.get("id").and_then(serde_json::Value::as_str).unwrap();
        let second_id = second.get("id").and_then(serde_json::Value::as_str).unwrap();
        let fingerprint = execute(&core, json!({
            "action":"documents.fingerprint",
            "payload":{"id":first_id}
        })).unwrap();
        assert_eq!(fingerprint.get("contentHash").and_then(serde_json::Value::as_str).unwrap().len(), 64);
        let duplicates = execute(&core, json!({
            "action":"documents.findDuplicates",
            "payload":{"id":first_id}
        })).unwrap();
        assert_eq!(duplicates.as_array().unwrap().len(), 1);
        assert_eq!(duplicates[0].get("id").and_then(serde_json::Value::as_str), Some(second_id));

        let unknown = execute(&core, json!({"action":"not.real"}));
        assert!(unknown.is_err());

        let invalid_page_count = execute(&core, json!({
            "action":"documents.register",
            "payload":{"path":"bad.pdf","fileName":"bad.pdf","pageCount":-1}
        }));
        assert!(invalid_page_count.is_err());

        let invalid_page_type = execute(&core, json!({
            "action":"annotations.list",
            "payload":{"documentId":id,"page":"two"}
        }));
        assert!(invalid_page_type.is_err());

        let invalid_zoom = execute(&core, json!({
            "action":"documents.open",
            "payload":{"id":id,"page":1,"zoom":"wide"}
        }));
        assert!(invalid_zoom.is_err());

        let invalid_favorites_filter = execute(&core, json!({
            "action":"documents.list",
            "payload":{"favoritesOnly":"yes"}
        }));
        assert!(invalid_favorites_filter.is_err());

        drop(core);
        std::fs::remove_dir_all(root).expect("test workspace should be removable");
    }
}
