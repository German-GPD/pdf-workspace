use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sha2::{Digest, Sha256};

use crate::annotations;
use crate::database::Database;
use crate::documents;
use crate::error::{CoreError, CoreResult};
use crate::library;
use crate::models::{AnnotationRecord, Bookmark, Collection, Document, RecentDocument, Setting};
use crate::settings;
use crate::workspace::{self, WorkspaceInfo};

fn sha256_file(path: &Path) -> CoreResult<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn recover_managed_trash(root: &Path, connection: &rusqlite::Connection) -> CoreResult<()> {
    let trash_root = root.join("cache").join("trash");
    if !trash_root.exists() {
        return Ok(());
    }
    let library_root = root.join("library").canonicalize()?;

    for entry in std::fs::read_dir(&trash_root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let trash_path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let bytes = name.as_bytes();
        if bytes.len() < 74 || bytes.get(36) != Some(&b'-') || bytes.get(73) != Some(&b'-') {
            continue;
        }
        let document_id = &name[..36];
        if uuid::Uuid::parse_str(document_id).is_err()
            || uuid::Uuid::parse_str(&name[37..73]).is_err()
        {
            continue;
        }

        let Some(document) = documents::get(connection, document_id)? else {
            std::fs::remove_file(&trash_path)?;
            continue;
        };
        let original = Path::new(&document.path);
        let Some(file_name) = original.file_name() else {
            continue;
        };
        let Some(parent) = original.parent() else {
            continue;
        };
        let Ok(parent) = parent.canonicalize() else {
            continue;
        };
        if !parent.starts_with(&library_root) {
            continue;
        }

        let destination = parent.join(file_name);
        if destination.exists() {
            if sha256_file(&destination)? == sha256_file(&trash_path)? {
                std::fs::remove_file(&trash_path)?;
            } else {
                let conflict = trash_root.join(format!(
                    "recovery-conflict-{}-{}",
                    uuid::Uuid::new_v4(),
                    name
                ));
                std::fs::rename(&trash_path, conflict)?;
            }
        } else {
            std::fs::rename(&trash_path, &destination)?;
        }
    }
    Ok(())
}

pub struct Core {
    root: PathBuf,
    database: Mutex<Database>,
    // Acquire before the database mutex for operations touching managed files.
    file_operations: Mutex<()>,
}

impl Core {
    pub fn open(root: impl AsRef<Path>) -> CoreResult<Self> {
        let root = root.as_ref().to_path_buf();
        workspace::initialize(root.clone())?;
        let root = root.canonicalize()?;
        let info = workspace::get_info(root.clone());
        let database = Database::open(Path::new(&info.database_path))?;
        recover_managed_trash(&root, database.connection())?;
        Ok(Self {
            root,
            database: Mutex::new(database),
            file_operations: Mutex::new(()),
        })
    }

    pub fn workspace_info(&self) -> CoreResult<WorkspaceInfo> {
        let mut info = workspace::get_info(self.root.clone());
        let database = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        info.schema_version = database.schema_version()?;
        Ok(info)
    }

    pub fn import_legacy_data(&self, data: &serde_json::Value) -> CoreResult<crate::models::LegacyImportReport> {
        use rusqlite::params;
        use crate::models::LegacyImportReport;

        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.transaction(|transaction| {
            const IMPORT_MARKER: &str = "migration.localStorage.v1";
            if settings::get(transaction, IMPORT_MARKER)?.is_some() {
                return Ok(LegacyImportReport {
                    already_imported: true,
                    recent_documents: 0,
                    library_documents: 0,
                    annotations: 0,
                    skipped_items: 0,
                });
            }

            let has_snapshot_data = ["recent", "library", "annotations"].iter()
                .any(|key| data.get(*key).is_some_and(serde_json::Value::is_array))
                || data.get("theme").and_then(serde_json::Value::as_str).is_some();
            if !data.is_object() || !has_snapshot_data {
                return Err(CoreError::InvalidInput(
                    "Legacy import requires array fields for recent, library, or annotations, or a string theme".into(),
                ));
            }
            for key in ["recent", "library", "annotations"] {
                if data.get(key).is_some_and(|value| !value.is_null() && !value.is_array()) {
                    return Err(CoreError::InvalidInput(format!("Legacy field '{key}' must be an array")));
                }
            }
            if data.get("theme").is_some_and(|value| !value.is_null() && !value.is_string()) {
                return Err(CoreError::InvalidInput("Legacy field 'theme' must be a string or null".into()));
            }

            let mut report = LegacyImportReport {
                already_imported: false,
                recent_documents: 0,
                library_documents: 0,
                annotations: 0,
                skipped_items: 0,
            };

            let timestamp = |value: Option<&serde_json::Value>| -> i64 {
                value.and_then(serde_json::Value::as_i64)
                    .map(|milliseconds| if milliseconds > 10_000_000_000 { milliseconds / 1000 } else { milliseconds })
                    .filter(|seconds| *seconds > 0)
                    .unwrap_or_else(crate::now_unix)
            };

            if let Some(items) = data.get("recent").and_then(serde_json::Value::as_array) {
                for item in items {
                    let path = item.get("path").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                    let name = item.get("name").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                    if path.is_empty() || name.is_empty() || path.len() > 32_768 || name.chars().count() > 255 {
                        report.skipped_items += 1;
                        continue;
                    }
                    let document = documents::register(transaction, path, name, None, None)?;
                    let opened_at = timestamp(item.get("openedAt"));
                    transaction.execute(
                        "UPDATE documents SET last_opened_at = ?2 WHERE id = ?1",
                        params![document.id, opened_at],
                    )?;
                    transaction.execute(
                        "INSERT INTO recent_documents(document_id, opened_at, last_page, zoom)
                         VALUES (?1, ?2, 1, 1.0)
                         ON CONFLICT(document_id) DO UPDATE SET opened_at = MAX(opened_at, excluded.opened_at)",
                        params![document.id, opened_at],
                    )?;
                    report.recent_documents += 1;
                }
            }

            if let Some(items) = data.get("library").and_then(serde_json::Value::as_array) {
                for item in items {
                    let path = item.get("path").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                    let name = item.get("name").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                    if path.is_empty() || name.is_empty() || path.len() > 32_768 || name.chars().count() > 255 {
                        report.skipped_items += 1;
                        continue;
                    }
                    let document = documents::register(transaction, path, name, None, None)?;
                    documents::set_in_library(transaction, &document.id, true)?;
                    report.library_documents += 1;
                }
            }

            if let Some(groups) = data.get("annotations").and_then(serde_json::Value::as_array) {
                for group in groups {
                    let path = group.get("path").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                    let name = group.get("name").and_then(serde_json::Value::as_str).unwrap_or("").trim();
                    let Some(items) = group.get("items").and_then(serde_json::Value::as_array) else {
                        report.skipped_items += 1;
                        continue;
                    };
                    if path.is_empty() || name.is_empty() || path.len() > 32_768 || name.chars().count() > 255 {
                        report.skipped_items += items.len() as u32;
                        continue;
                    }
                    let document = documents::register(transaction, path, name, None, None)?;
                    for markup in items {
                        let Some(page) = markup.get("page").and_then(serde_json::Value::as_u64)
                            .and_then(|value| u32::try_from(value).ok()) else {
                                report.skipped_items += 1;
                                continue;
                            };
                        if page == 0 {
                            report.skipped_items += 1;
                            continue;
                        }
                        let kind = markup.get("tool").and_then(serde_json::Value::as_str)
                            .filter(|value| !value.trim().is_empty() && value.chars().count() <= 40)
                            .unwrap_or("pen");
                        let payload = serde_json::json!({
                            "color": markup.get("color")
                                .filter(|value| value.is_string())
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                            "size": markup.get("size")
                                .filter(|value| value.is_number())
                                .cloned()
                                .unwrap_or(serde_json::Value::Null),
                            "points": markup.get("points")
                                .and_then(serde_json::Value::as_array)
                                .cloned()
                                .map(serde_json::Value::Array)
                                .unwrap_or_else(|| serde_json::Value::Array(Vec::new()))
                        });
                        if serde_json::to_vec(&payload)?.len() > 5 * 1024 * 1024 {
                            report.skipped_items += 1;
                            continue;
                        }
                        annotations::save_annotation(transaction, &document.id, page, kind, &payload)?;
                        report.annotations += 1;
                    }
                }
            }

            if let Some(theme) = data.get("theme").and_then(serde_json::Value::as_str) {
                settings::set(transaction, "appearance.theme", &serde_json::Value::String(theme.to_string()))?;
            }

            settings::set(transaction, IMPORT_MARKER, &serde_json::Value::Bool(true))?;
            Ok(report)
        })
    }

    pub fn integrity_check(&self) -> CoreResult<String> {
        self.database
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .integrity_check()
    }

    /// Copies a validated PDF into the application-managed library and registers it.
    /// The copied file is removed if database registration fails.
    pub fn import_pdf_into_library(&self, source_path: &str, page_count: Option<u32>) -> CoreResult<Document> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let source_path = source_path.trim();
        if source_path.is_empty() {
            return Err(CoreError::InvalidInput("Source PDF path is required".into()));
        }
        let source = Path::new(source_path).canonicalize()?;
        if !source.is_file() || !source.extension().and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("pdf"))
        {
            return Err(CoreError::InvalidInput("Source must be an existing PDF file".into()));
        }

        let mut file = std::fs::File::open(&source)?;
        let file_size = file.metadata()?.len();
        let mut header = [0_u8; 1024];
        let read = file.read(&mut header)?;
        if !header[..read].windows(5).any(|window| window == b"%PDF-") {
            return Err(CoreError::InvalidInput("The selected file does not contain a PDF header".into()));
        }
        let mut hasher = Sha256::new();
        let mut hash_buffer = [0_u8; 64 * 1024];
        loop {
            let count = file.read(&mut hash_buffer)?;
            if count == 0 {
                break;
            }
            hasher.update(&hash_buffer[..count]);
        }
        let content_hash = format!("{:x}", hasher.finalize());
        file.seek(SeekFrom::Start(0))?;

        let existing_candidates = {
            let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
            let managed_root = self.root.join("library").canonicalize()?;
            documents::find_by_hash(db.connection(), &content_hash, None)?
                .into_iter()
                .filter(|document| {
                    document.is_in_library
                        && Path::new(&document.path).canonicalize()
                            .is_ok_and(|path| path.is_file() && path.starts_with(&managed_root))
                })
                .collect::<Vec<_>>()
        };

        for candidate in existing_candidates {
            if let Ok(refreshed) = self.fingerprint_document_unlocked(&candidate.id) {
                if refreshed.content_hash.as_deref() == Some(content_hash.as_str()) {
                    return Ok(refreshed);
                }
            }
        }

        let original_name = source.file_name().and_then(|value| value.to_str()).unwrap_or("document.pdf");
        let safe_name: String = original_name.chars()
            .map(|character| if character.is_control() || ['<', '>', ':', '"', '/', '\\', '|', '?', '*'].contains(&character) { '_' } else { character })
            .collect();
        let stored_name = if safe_name.trim().is_empty() { "document.pdf".to_string() } else { safe_name };
        // Keep the on-disk component short and independent from user-controlled names.
        let unique_name = format!("{}.pdf", uuid::Uuid::new_v4());
        let library_root = self.root.join("library");
        std::fs::create_dir_all(&library_root)?;
        let destination = library_root.join(unique_name);
        let temporary = destination.with_extension("pdf.tmp");

        let copy_result = (|| -> CoreResult<()> {
            let mut output = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            let copied = std::io::copy(&mut file, &mut output)?;
            if copied != file_size {
                return Err(CoreError::InvalidInput("The source PDF changed while it was being copied".into()));
            }
            output.flush()?;
            output.sync_all()?;
            std::fs::rename(&temporary, &destination)?;
            Ok(())
        })();

        if let Err(error) = copy_result {
            let _ = std::fs::remove_file(&temporary);
            return Err(error);
        }

        let copied_hash = match sha256_file(&destination) {
            Ok(hash) => hash,
            Err(error) => {
                let _ = std::fs::remove_file(&destination);
                return Err(error);
            }
        };
        if copied_hash != content_hash {
            let _ = std::fs::remove_file(&destination);
            return Err(CoreError::InvalidInput("The PDF changed while it was being copied; import was cancelled".into()));
        }

        let destination_string = destination.to_string_lossy().into_owned();
        let registration = (|| -> CoreResult<Document> {
            let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
            db.transaction(|transaction| {
                let document = documents::register(
                    transaction,
                    &destination_string,
                    &stored_name,
                    Some(file_size),
                    page_count,
                )?;
                let document = documents::set_in_library(transaction, &document.id, true)?;
                documents::set_content_hash(transaction, &document.id, &content_hash)
            })
        })();

        match registration {
            Ok(document) => Ok(document),
            Err(error) => {
                let _ = std::fs::remove_file(&destination);
                Err(error)
            }
        }
    }

    /// Removes only a managed-library copy. External source PDFs are never deleted.
    /// The file is first moved to a private trash staging area; if the database
    /// transaction fails, the file is moved back to its original location.
    pub fn remove_managed_pdf(&self, id: &str) -> CoreResult<()> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let document = documents::get(db.connection(), id)?
            .ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))?;
        let library_root = self.root.join("library").canonicalize()?;
        let original = Path::new(&document.path);
        let file_name = original.file_name()
            .ok_or_else(|| CoreError::InvalidInput("Managed document path has no file name".into()))?;
        let parent = original.parent()
            .ok_or_else(|| CoreError::InvalidInput("Managed document path has no parent directory".into()))?
            .canonicalize()?;
        if !parent.starts_with(&library_root) {
            return Err(CoreError::InvalidInput("Only files inside the managed library can be deleted by this operation".into()));
        }

        let candidate = parent.join(file_name);
        let staged = if candidate.exists() {
            let canonical_candidate = candidate.canonicalize()?;
            if !canonical_candidate.starts_with(&library_root) || !canonical_candidate.is_file() {
                return Err(CoreError::InvalidInput("Managed library entry is not a regular file inside the library".into()));
            }
            let trash_root = self.root.join("cache").join("trash");
            std::fs::create_dir_all(&trash_root)?;
            let trash_path = trash_root.join(format!("{}-{}-{}", id, uuid::Uuid::new_v4(), file_name.to_string_lossy()));
            std::fs::rename(&canonical_candidate, &trash_path)?;
            Some((canonical_candidate, trash_path))
        } else {
            None
        };

        if let Err(error) = db.transaction(|transaction| documents::remove(transaction, id)) {
            if let Some((original_path, trash_path)) = staged {
                let _ = std::fs::rename(trash_path, original_path);
            }
            return Err(error);
        }

        if let Some((_, trash_path)) = staged {
            let _ = std::fs::remove_file(trash_path);
        }
        Ok(())
    }

    /// Reports whether each registered document path currently resolves to a regular file.
    pub fn check_document_availability(&self) -> CoreResult<Vec<crate::models::DocumentAvailability>> {
        let documents = self.list_documents(None, false)?;
        Ok(documents.into_iter().map(|document| {
            let path = PathBuf::from(&document.path);
            let exists = path.exists();
            let is_file = path.is_file();
            crate::models::DocumentAvailability {
                id: document.id,
                path: document.path,
                exists,
                is_file,
            }
        }).collect())
    }

    pub fn register_document(
        &self, path: &str, file_name: &str, file_size: Option<u64>, page_count: Option<u32>,
    ) -> CoreResult<Document> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::register(db.connection(), path, file_name, file_size, page_count)
    }

    pub fn get_document(&self, id: &str) -> CoreResult<Option<Document>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::get(db.connection(), id)
    }

    pub fn list_documents(&self, query: Option<&str>, favorites_only: bool) -> CoreResult<Vec<Document>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::list(db.connection(), query, favorites_only)
    }

    pub fn mark_document_opened(&self, id: &str, page: u32, zoom: f64) -> CoreResult<RecentDocument> {
        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.transaction(|transaction| documents::mark_opened(transaction, id, page, zoom))
    }

    pub fn update_reading_position(&self, id: &str, page: u32, zoom: f64) -> CoreResult<RecentDocument> {
        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.transaction(|transaction| documents::update_position(transaction, id, page, zoom))
    }

    pub fn list_recent_documents(&self, limit: u32) -> CoreResult<Vec<RecentDocument>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::list_recent(db.connection(), limit)
    }

    pub fn set_document_in_library(&self, id: &str, in_library: bool) -> CoreResult<Document> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::set_in_library(db.connection(), id, in_library)
    }

    pub fn list_library_documents(&self, query: Option<&str>) -> CoreResult<Vec<Document>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::list_library(db.connection(), query)
    }

    pub fn relocate_document(&self, id: &str, new_path: &str, new_file_name: &str) -> CoreResult<Document> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::relocate(db.connection(), id, new_path, new_file_name)
    }

    pub fn clear_recent_documents(&self) -> CoreResult<()> {
        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.transaction(|transaction| documents::clear_recent(transaction))
    }

    pub fn create_backup(&self) -> CoreResult<String> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let backup_name = format!("pdf-workspace-{}-{}.sqlite3", crate::now_unix(), uuid::Uuid::new_v4());
        let destination = self.root.join("backups").join(backup_name);
        db.backup_to(&destination)?;
        match Database::verify_file(&destination) {
            Ok(status) if status == "ok" => Ok(destination.to_string_lossy().into_owned()),
            Ok(status) => {
                let _ = std::fs::remove_file(&destination);
                Err(CoreError::InvalidInput(format!("Created backup failed verification: {status}")))
            }
            Err(error) => {
                let _ = std::fs::remove_file(&destination);
                Err(error)
            }
        }
    }

    pub fn prune_backups(&self, keep_latest: usize) -> CoreResult<u32> {
        let _database_guard = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let backup_root = self.root.join("backups");
        let keep_latest = keep_latest.clamp(1, 100);
        let mut entries = std::fs::read_dir(&backup_root)?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                let path = entry.path();
                let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
                if !file_type.is_file()
                    || path.extension().and_then(|ext| ext.to_str()) != Some("sqlite3")
                    || !(file_name.starts_with("pdf-workspace-") || file_name.starts_with("pre-restore-"))
                {
                    return None;
                }
                let modified = entry.metadata().ok()?.modified().ok()?;
                Some((entry.path(), modified))
            })
            .collect::<Vec<_>>();

        entries.sort_by(|left, right| right.1.cmp(&left.1));
        let mut removed = 0_u32;
        for (path, _) in entries.into_iter().skip(keep_latest) {
            std::fs::remove_file(path)?;
            removed = removed.saturating_add(1);
        }
        Ok(removed)
    }

    pub fn restore_backup(&self, path: &str) -> CoreResult<String> {
        let backup_root = self.root.join("backups").canonicalize()?;
        let candidate = Path::new(path).canonicalize()?;
        if !candidate.starts_with(&backup_root) {
            return Err(CoreError::InvalidInput("Backup must be located inside the workspace backups directory".into()));
        }

        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let safety_name = format!("pre-restore-{}-{}.sqlite3", crate::now_unix(), uuid::Uuid::new_v4());
        let safety_path = self.root.join("backups").join(safety_name);
        db.backup_to(&safety_path)?;
        match Database::verify_file(&safety_path) {
            Ok(status) if status == "ok" => {}
            Ok(status) => {
                let _ = std::fs::remove_file(&safety_path);
                return Err(CoreError::InvalidInput(format!("Pre-restore safety snapshot failed verification: {status}")));
            }
            Err(error) => {
                let _ = std::fs::remove_file(&safety_path);
                return Err(error);
            }
        }

        if let Err(restore_error) = db.restore_from(&candidate) {
            let rollback_result = db.restore_from(&safety_path);
            if let Err(rollback_error) = rollback_result {
                return Err(CoreError::InvalidInput(format!(
                    "Restore failed ({restore_error}); automatic rollback also failed ({rollback_error}). Safety backup: {}",
                    safety_path.to_string_lossy()
                )));
            }
            return Err(restore_error);
        }

        Ok(safety_path.to_string_lossy().into_owned())
    }

    pub fn verify_backup(&self, path: &str) -> CoreResult<String> {
        let _database_guard = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let backup_root = self.root.join("backups").canonicalize()?;
        let candidate = Path::new(path).canonicalize()?;
        if !candidate.starts_with(&backup_root) {
            return Err(CoreError::InvalidInput("Backup must be located inside the workspace backups directory".into()));
        }
        Database::verify_file(&candidate)
    }

    /// Computes and persists a SHA-256 fingerprint for a registered PDF.
    fn fingerprint_document_unlocked(&self, id: &str) -> CoreResult<Document> {
        use sha2::{Digest, Sha256};
        use std::io::{Read, Seek, SeekFrom};

        let document = self.get_document(id)?
            .ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))?;
        let path = Path::new(&document.path);
        if !path.extension().and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("pdf"))
        {
            return Err(CoreError::InvalidInput("Document fingerprinting requires a PDF file".into()));
        }
        let mut file = std::fs::File::open(path)?;
        let metadata_before = file.metadata()?;
        if !metadata_before.is_file() {
            return Err(CoreError::InvalidInput("Document path is not a regular file".into()));
        }
        let mut header = [0_u8; 1024];
        let read = file.read(&mut header)?;
        if !header[..read].windows(5).any(|window| window == b"%PDF-") {
            return Err(CoreError::InvalidInput("The selected file does not contain a PDF header".into()));
        }
        file.seek(SeekFrom::Start(0))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 { break; }
            hasher.update(&buffer[..count]);
        }
        let metadata_after = file.metadata()?;
        if metadata_before.len() != metadata_after.len()
            || metadata_before.modified().ok() != metadata_after.modified().ok()
        {
            return Err(CoreError::InvalidInput("The PDF changed while its fingerprint was being calculated".into()));
        }
        let hash = format!("{:x}", hasher.finalize());

        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::set_content_hash(db.connection(), id, &hash)
    }

    pub fn fingerprint_document(&self, id: &str) -> CoreResult<Document> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        self.fingerprint_document_unlocked(id)
    }

    /// Returns other registered documents with identical file contents.
    pub fn find_duplicate_documents(&self, id: &str) -> CoreResult<Vec<Document>> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let document = self.fingerprint_document_unlocked(id)?;
        let hash = document.content_hash.ok_or_else(|| {
            CoreError::InvalidInput("Document fingerprint could not be calculated".into())
        })?;
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::find_by_hash(db.connection(), &hash, Some(id))
    }

    pub fn set_document_favorite(&self, id: &str, favorite: bool) -> CoreResult<Document> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::set_favorite(db.connection(), id, favorite)
    }

    /// Removes only an external document record. Managed library files must use
    /// remove_managed_pdf so their file and database record stay in sync.
    pub fn remove_document(&self, id: &str) -> CoreResult<()> {
        let _file_operation = self.file_operations.lock().map_err(|_| CoreError::LockPoisoned)?;
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let document = documents::get(db.connection(), id)?
            .ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))?;
        let library_root = self.root.join("library").canonicalize()?;
        if Path::new(&document.path).canonicalize()
            .is_ok_and(|path| path.starts_with(&library_root))
        {
            return Err(CoreError::InvalidInput(
                "Managed library files must be removed with library.removeManagedPdf".into(),
            ));
        }
        documents::remove(db.connection(), id)
    }

    pub fn create_collection(&self, name: &str, description: Option<&str>) -> CoreResult<Collection> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::create_collection(db.connection(), name, description)
    }

    pub fn list_collections(&self) -> CoreResult<Vec<Collection>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::list_collections(db.connection())
    }

    pub fn update_collection(
        &self, id: &str, name: &str, description: Option<&str>,
    ) -> CoreResult<Collection> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::update_collection(db.connection(), id, name, description)
    }

    pub fn list_collection_documents(&self, collection_id: &str) -> CoreResult<Vec<Document>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::list_collection_documents(db.connection(), collection_id)
    }

    pub fn add_document_to_collection(&self, collection_id: &str, document_id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::add_document(db.connection(), collection_id, document_id)
    }

    pub fn remove_document_from_collection(&self, collection_id: &str, document_id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::remove_document(db.connection(), collection_id, document_id)
    }

    pub fn delete_collection(&self, id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        library::delete_collection(db.connection(), id)
    }

    pub fn create_note(&self, document_id: &str, page: u32, title: &str, content: &str) -> CoreResult<crate::models::Note> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        crate::notes::create(db.connection(), document_id, page, title, content)
    }

    pub fn update_note(&self, id: &str, page: u32, title: &str, content: &str) -> CoreResult<crate::models::Note> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        crate::notes::update(db.connection(), id, page, title, content)
    }

    pub fn get_note(&self, id: &str) -> CoreResult<Option<crate::models::Note>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        crate::notes::get(db.connection(), id)
    }

    pub fn list_notes(&self, document_id: &str) -> CoreResult<Vec<crate::models::Note>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        crate::notes::list(db.connection(), document_id)
    }

    pub fn delete_note(&self, id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        crate::notes::delete(db.connection(), id)
    }

    pub fn save_annotation(
        &self, document_id: &str, page: u32, kind: &str, payload: &serde_json::Value,
    ) -> CoreResult<AnnotationRecord> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::save_annotation(db.connection(), document_id, page, kind, payload)
    }

    pub fn replace_annotations(
        &self,
        document_id: &str,
        items: &[crate::models::AnnotationInput],
    ) -> CoreResult<Vec<AnnotationRecord>> {
        let mut db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        db.transaction(|transaction| {
            if documents::get(transaction, document_id)?.is_none() {
                return Err(CoreError::NotFound(format!("Document '{document_id}'")));
            }
            transaction.execute("DELETE FROM annotations WHERE document_id = ?1", [document_id])?;
            let mut saved = Vec::with_capacity(items.len());
            for item in items {
                saved.push(annotations::save_annotation(
                    transaction,
                    document_id,
                    item.page,
                    &item.kind,
                    &item.payload,
                )?);
            }
            Ok(saved)
        })
    }

    pub fn list_annotations(&self, document_id: &str, page: Option<u32>) -> CoreResult<Vec<AnnotationRecord>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::list_annotations(db.connection(), document_id, page)
    }

    pub fn update_annotation(
        &self, id: &str, page: u32, kind: &str, payload: &serde_json::Value,
    ) -> CoreResult<AnnotationRecord> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::update_annotation(db.connection(), id, page, kind, payload)
    }

    pub fn delete_annotation(&self, id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::delete_annotation(db.connection(), id)
    }

    pub fn add_bookmark(&self, document_id: &str, page: u32, label: &str) -> CoreResult<Bookmark> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::add_bookmark(db.connection(), document_id, page, label)
    }

    pub fn list_bookmarks(&self, document_id: &str) -> CoreResult<Vec<Bookmark>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::list_bookmarks(db.connection(), document_id)
    }

    pub fn delete_bookmark(&self, id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::delete_bookmark(db.connection(), id)
    }

    pub fn set_setting(&self, key: &str, value: &serde_json::Value) -> CoreResult<Setting> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        settings::set(db.connection(), key, value)
    }

    pub fn get_setting(&self, key: &str) -> CoreResult<Option<Setting>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        settings::get(db.connection(), key)
    }

    pub fn list_settings(&self) -> CoreResult<Vec<Setting>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        settings::list(db.connection())
    }

    pub fn remove_setting(&self, key: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        settings::remove(db.connection(), key)
    }
}


#[cfg(test)]
mod tests {
    use super::Core;
    use std::path::Path;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn core_persists_documents_library_annotations_bookmarks_and_settings() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-core-{}", Uuid::new_v4()));
        let core = Core::open(&root).expect("core should initialize");
        let info = core.workspace_info().expect("workspace info should be available");
        assert_eq!(info.schema_version, 5);
        assert!(info.database_path.ends_with("pdf-workspace.sqlite3"));

        core.register_document("literal-search.pdf", "report_100%_final.pdf", None, None).unwrap();
        core.register_document("wildcard-search.pdf", "reportX100Yfinal.pdf", None, None).unwrap();
        assert_eq!(core.list_documents(Some("100%_"), false).unwrap().len(), 1);

        let document = core.register_document(
            "C:/Documents/sample.pdf",
            "sample.pdf",
            Some(2048),
            Some(12),
        ).expect("document should register");
        let favorite = core.set_document_favorite(&document.id, true).unwrap();
        assert!(favorite.is_favorite);
        let in_library = core.set_document_in_library(&document.id, true).unwrap();
        assert!(in_library.is_in_library);

        let opened = core.mark_document_opened(&document.id, 3, 1.25)
            .expect("document should be marked as opened");
        let updated_position = core.update_reading_position(&document.id, 7, 1.5)
            .expect("reading position should be updated");
        assert_eq!(updated_position.last_page, 7);
        assert_eq!(updated_position.zoom, 1.5);
        assert_eq!(updated_position.opened_at, opened.opened_at);
        assert_eq!(core.list_recent_documents(10).unwrap().len(), 1);

        let collection = core.create_collection("Study", Some("School documents"))
            .expect("collection should be created");
        core.add_document_to_collection(&collection.id, &document.id)
            .expect("document should be added to collection");
        assert_eq!(core.list_collections().unwrap()[0].document_count, 1);
        assert_eq!(core.list_collection_documents(&collection.id).unwrap().len(), 1);
        core.update_collection(&collection.id, "Study material", Some("Updated description"))
            .expect("collection should be editable");
        core.remove_document_from_collection(&collection.id, &document.id).unwrap();
        assert!(core.list_collection_documents(&collection.id).unwrap().is_empty());
        core.add_document_to_collection(&collection.id, &document.id).unwrap();
        core.delete_collection(&collection.id).unwrap();
        assert!(core.list_collections().unwrap().is_empty());

        core.save_annotation(&document.id, 2, "pen", &json!({"points":[[0.1,0.2]]}))
            .expect("annotation should be saved");
        assert_eq!(core.list_annotations(&document.id, None).unwrap().len(), 1);
        let annotation = core.list_annotations(&document.id, None).unwrap().remove(0);
        core.update_annotation(
            &annotation.id,
            3,
            "highlighter",
            &json!({"color":"#ffff00","opacity":0.4}),
        ).expect("annotation should be editable");
        let updated_annotation = core.list_annotations(&document.id, Some(3)).unwrap();
        assert_eq!(updated_annotation[0].kind, "highlighter");
        core.replace_annotations(&document.id, &[
            crate::models::AnnotationInput {
                page: 1,
                kind: "marker".into(),
                payload: json!({"color":"#ffff00","size":8,"points":[{"x":0.1,"y":0.3}]}),
            },
            crate::models::AnnotationInput {
                page: 2,
                kind: "pen".into(),
                payload: json!({"color":"#ff0000","size":2,"points":[{"x":0.4,"y":0.6}]}),
            },
        ]).expect("annotation set should be replaced atomically");
        assert_eq!(core.list_annotations(&document.id, None).unwrap().len(), 2);
        let annotation_to_delete = core.list_annotations(&document.id, None).unwrap().remove(0);
        core.delete_annotation(&annotation_to_delete.id).unwrap();
        assert_eq!(core.list_annotations(&document.id, None).unwrap().len(), 1);

        let bookmark = core.add_bookmark(&document.id, 4, "Important page")
            .expect("bookmark should be created");
        assert_eq!(core.list_bookmarks(&document.id).unwrap().len(), 1);
        core.delete_bookmark(&bookmark.id).unwrap();
        assert!(core.list_bookmarks(&document.id).unwrap().is_empty());

        let note = core.create_note(&document.id, 5, "Meeting", "Review the highlighted section")
            .expect("note should be created");
        core.update_note(&note.id, 6, "Meeting notes", "Updated note content")
            .expect("note should be updated");
        assert_eq!(core.get_note(&note.id).unwrap().unwrap().title, "Meeting notes");
        assert_eq!(core.list_notes(&document.id).unwrap().len(), 1);
        core.delete_note(&note.id).expect("note should be deleted");
        assert!(core.list_notes(&document.id).unwrap().is_empty());

        core.set_setting("appearance.theme", &json!("dark"))
            .expect("setting should be saved");
        assert_eq!(
            core.get_setting("appearance.theme").unwrap().unwrap().value,
            json!("dark")
        );
        assert_eq!(core.integrity_check().unwrap(), "ok");
        let backup_path = core.create_backup().expect("database backup should be created");
        assert_eq!(core.verify_backup(&backup_path).unwrap(), "ok");
        core.clear_recent_documents().unwrap();
        assert!(core.list_recent_documents(10).unwrap().is_empty());

        drop(core);
        std::fs::remove_dir_all(root).expect("test workspace should be removable");
    }

    #[test]
    fn fingerprints_find_identical_pdf_contents() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-hash-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let core = Core::open(root.join("workspace")).unwrap();
        let first_path = root.join("first.pdf");
        let second_path = root.join("second.pdf");
        let contents = b"%PDF-1.7\\nidentical content";
        std::fs::write(&first_path, contents).unwrap();
        std::fs::write(&second_path, contents).unwrap();

        let first = core.register_document(first_path.to_str().unwrap(), "first.pdf", None, None).unwrap();
        let second = core.register_document(second_path.to_str().unwrap(), "second.pdf", None, None).unwrap();
        let duplicates = core.find_duplicate_documents(&first.id).unwrap();
        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].id, second.id);
        assert_eq!(duplicates[0].content_hash, core.get_document(&first.id).unwrap().unwrap().content_hash);

        drop(core);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn availability_reports_missing_and_existing_document_files() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-availability-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let core = Core::open(root.join("workspace")).unwrap();
        let missing = core.register_document("missing.pdf", "missing.pdf", None, None).unwrap();
        let actual = root.join("available.pdf");
        std::fs::write(&actual, b"%PDF-1.7\\n").unwrap();
        let present = core.register_document(actual.to_str().unwrap(), "available.pdf", None, None).unwrap();

        let statuses = core.check_document_availability().unwrap();
        assert_eq!(statuses.len(), 2);
        assert!(statuses.iter().any(|item| item.id == missing.id && !item.exists && !item.is_file));
        assert!(statuses.iter().any(|item| item.id == present.id && item.exists && item.is_file));

        drop(core);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn relocate_requires_an_existing_pdf_and_stores_canonical_path() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-relocate-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let core = Core::open(root.join("workspace")).unwrap();
        let document = core.register_document("missing.pdf", "missing.pdf", None, None).unwrap();
        assert!(core.relocate_document(&document.id, "still-missing.pdf", "still-missing.pdf").is_err());

        let actual = root.join("moved.pdf");
        std::fs::write(&actual, b"%PDF-1.7\\n").unwrap();
        let relocated = core.relocate_document(&document.id, actual.to_str().unwrap(), "moved.pdf").unwrap();
        assert_eq!(relocated.path, actual.canonicalize().unwrap().to_string_lossy().into_owned());

        drop(core);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn startup_recovers_interrupted_managed_pdf_deletion() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-trash-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let workspace = root.join("workspace");
        let source = root.join("source.pdf");
        std::fs::write(&source, b"%PDF-1.7\\nrecovery fixture").unwrap();

        let core = Core::open(&workspace).unwrap();
        let imported = core.import_pdf_into_library(source.to_str().unwrap(), None).unwrap();
        let original_path = Path::new(&imported.path).to_path_buf();
        let document_id = imported.id.clone();
        drop(core);

        let trash_root = workspace.join("cache").join("trash");
        std::fs::create_dir_all(&trash_root).unwrap();
        let staged = trash_root.join(format!("{}-{}-{}", document_id, Uuid::new_v4(), "managed.pdf"));
        std::fs::rename(&original_path, &staged).unwrap();

        let reopened = Core::open(&workspace).unwrap();
        assert!(original_path.is_file());
        assert!(reopened.get_document(&document_id).unwrap().is_some());
        assert_eq!(std::fs::read_dir(&trash_root).unwrap().count(), 0);

        drop(reopened);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn managed_pdf_import_copies_and_registers_only_pdf_files() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-import-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.pdf");
        std::fs::write(&source, b"%PDF-1.7\n% test fixture").unwrap();
        let workspace = root.join("workspace");
        let core = Core::open(&workspace).unwrap();

        let imported = core.import_pdf_into_library(source.to_str().unwrap(), Some(1)).unwrap();
        assert!(imported.is_in_library);
        assert!(imported.content_hash.as_ref().is_some_and(|hash| hash.len() == 64));
        let duplicate_source = root.join("same-content.pdf");
        std::fs::write(&duplicate_source, b"%PDF-1.7\n% test fixture").unwrap();
        let duplicate = core.import_pdf_into_library(duplicate_source.to_str().unwrap(), Some(1)).unwrap();
        assert_eq!(duplicate.id, imported.id, "identical PDF content should reuse the managed library entry");
        let managed_path = std::path::Path::new(&imported.path).to_path_buf();
        assert!(managed_path.is_file());
        assert_eq!(core.list_library_documents(None).unwrap().len(), 1);
        assert!(core.remove_document(&imported.id).is_err(), "managed copies require the managed-delete workflow");

        // A managed file can be edited outside the app; stale hashes must not cause a false dedupe.
        std::fs::write(&managed_path, b"%PDF-1.7\\nmodified managed copy").unwrap();
        let reimported = core.import_pdf_into_library(source.to_str().unwrap(), Some(1)).unwrap();
        assert_ne!(reimported.id, imported.id);
        assert_eq!(core.list_library_documents(None).unwrap().len(), 2);

        core.remove_managed_pdf(&imported.id).unwrap();
        assert!(!managed_path.exists());
        assert!(source.is_file(), "the original PDF must remain untouched");
        assert!(core.get_document(&imported.id).unwrap().is_none());

        let invalid = root.join("not-a-pdf.pdf");
        std::fs::write(&invalid, b"not a PDF").unwrap();
        assert!(core.import_pdf_into_library(invalid.to_str().unwrap(), None).is_err());

        drop(core);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn document_delete_cascades_to_dependent_records() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-core-{}", Uuid::new_v4()));
        let core = Core::open(&root).expect("core should initialize");
        let document = core.register_document("sample.pdf", "sample.pdf", None, None).unwrap();
        core.mark_document_opened(&document.id, 1, 1.0).unwrap();
        core.add_bookmark(&document.id, 1, "Start").unwrap();
        core.remove_document(&document.id).unwrap();

        assert!(core.get_document(&document.id).unwrap().is_none());
        assert!(core.list_recent_documents(10).unwrap().is_empty());
        assert!(core.list_bookmarks(&document.id).unwrap().is_empty());

        drop(core);
        std::fs::remove_dir_all(root).expect("test workspace should be removable");
    }

    #[test]
    fn legacy_local_storage_import_is_atomic_and_idempotent() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-core-{}", Uuid::new_v4()));
        let core = Core::open(&root).expect("core should initialize");
        let legacy = json!({
            "recent": [
                {"name":"notes.pdf","path":"C:/Docs/notes.pdf","openedAt":1_800_000_000_000_i64}
            ],
            "library": [
                {"name":"notes.pdf","path":"C:/Docs/notes.pdf","addedAt":1_800_000_000_000_i64},
                {"name":"book.pdf","path":"C:/Docs/book.pdf","addedAt":1_800_000_000_000_i64}
            ],
            "annotations": [
                {
                    "name":"notes.pdf",
                    "path":"C:/Docs/notes.pdf",
                    "items":[
                        {"page":2,"tool":"pen","color":"#ff0000","size":3,"points":[{"x":0.2,"y":0.4}]}
                    ]
                }
            ],
            "theme":"dark"
        });

        assert!(core.import_legacy_data(&json!({})).is_err(), "empty snapshots must not consume the one-time migration marker");
        let first = core.import_legacy_data(&legacy).expect("legacy data should import");
        assert_eq!(first.recent_documents, 1);
        assert_eq!(first.library_documents, 2);
        assert_eq!(first.annotations, 1);
        assert_eq!(core.list_library_documents(None).unwrap().len(), 2);

        let second = core.import_legacy_data(&legacy).expect("second import should be safe");
        assert!(second.already_imported);
        assert_eq!(core.list_library_documents(None).unwrap().len(), 2);

        drop(core);
        std::fs::remove_dir_all(root).expect("test workspace should be removable");
    }


    #[test]
    fn backup_restore_keeps_a_safety_snapshot() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-core-{}", Uuid::new_v4()));
        let core = Core::open(&root).expect("core should initialize");
        let original = core.register_document("original.pdf", "original.pdf", None, None).unwrap();
        let backup = core.create_backup().expect("backup should be created");
        core.register_document("later.pdf", "later.pdf", None, None).unwrap();

        let safety_backup = core.restore_backup(&backup).expect("backup should restore");
        assert!(core.get_document(&original.id).unwrap().is_some());
        assert_eq!(core.list_documents(None, false).unwrap().len(), 1);
        assert_eq!(core.verify_backup(&safety_backup).unwrap(), "ok");
        assert_eq!(core.integrity_check().unwrap(), "ok");
        core.create_backup().unwrap();
        core.create_backup().unwrap();
        assert!(core.prune_backups(1).unwrap() >= 1);

        drop(core);
        std::fs::remove_dir_all(root).expect("test workspace should be removable");
    }


    #[test]
    fn document_search_treats_sql_wildcards_as_literal_characters() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-search-{}", Uuid::new_v4()));
        let core = Core::open(&root).unwrap();
        let percent = core.register_document("percent.pdf", "100% report.pdf", None, None).unwrap();
        let underscore = core.register_document("underscore.pdf", "under_score.pdf", None, None).unwrap();
        core.register_document("ordinary.pdf", "ordinary.pdf", None, None).unwrap();
        core.set_document_in_library(&percent.id, true).unwrap();
        core.set_document_in_library(&underscore.id, true).unwrap();

        let percent_results = core.list_documents(Some("%"), false).unwrap();
        assert_eq!(percent_results.len(), 1);
        assert_eq!(percent_results[0].id, percent.id);

        let underscore_results = core.list_library_documents(Some("_")).unwrap();
        assert_eq!(underscore_results.len(), 1);
        assert_eq!(underscore_results[0].id, underscore.id);

        drop(core);
        std::fs::remove_dir_all(root).unwrap();
    }

}
