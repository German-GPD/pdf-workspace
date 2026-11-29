use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::annotations;
use crate::database::Database;
use crate::documents;
use crate::error::{CoreError, CoreResult};
use crate::library;
use crate::models::{AnnotationRecord, Bookmark, Collection, Document, RecentDocument, Setting};
use crate::settings;
use crate::workspace::{self, WorkspaceInfo};

pub struct Core {
    root: PathBuf,
    database: Mutex<Database>,
}

impl Core {
    pub fn open(root: impl AsRef<Path>) -> CoreResult<Self> {
        let root = root.as_ref().to_path_buf();
        let info = workspace::initialize(root.clone())?;
        let database = Database::open(Path::new(&info.database_path))?;
        Ok(Self {
            root,
            database: Mutex::new(database),
        })
    }

    pub fn workspace_info(&self) -> CoreResult<WorkspaceInfo> {
        let mut info = workspace::get_info(self.root.clone());
        let database = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        info.schema_version = database.schema_version()?;
        Ok(info)
    }

    pub fn integrity_check(&self) -> CoreResult<String> {
        self.database
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .integrity_check()
    }

    pub fn register_document(
        &self, path: &str, file_name: &str, file_size: Option<u64>, page_count: Option<u32>,
    ) -> CoreResult<Document> {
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
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::mark_opened(db.connection(), id, page, zoom)
    }

    pub fn list_recent_documents(&self, limit: u32) -> CoreResult<Vec<RecentDocument>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::list_recent(db.connection(), limit)
    }

    pub fn set_document_in_library(&self, id: &str, in_library: bool) -> CoreResult<Document> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::set_in_library(db.connection(), id, in_library)
    }

    pub fn list_library_documents(&self, query: Option<&str>) -> CoreResult<Vec<Document>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::list_library(db.connection(), query)
    }

    pub fn relocate_document(&self, id: &str, new_path: &str, new_file_name: &str) -> CoreResult<Document> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::relocate(db.connection(), id, new_path, new_file_name)
    }

    pub fn clear_recent_documents(&self) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::clear_recent(db.connection())
    }

    pub fn create_backup(&self) -> CoreResult<String> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        let backup_name = format!("pdf-workspace-{}-{}.sqlite3", crate::now_unix(), uuid::Uuid::new_v4());
        let destination = self.root.join("backups").join(backup_name);
        db.backup_to(&destination)?;
        Ok(destination.to_string_lossy().into_owned())
    }

    pub fn verify_backup(&self, path: &str) -> CoreResult<String> {
        let backup_root = self.root.join("backups").canonicalize()?;
        let candidate = Path::new(path).canonicalize()?;
        if !candidate.starts_with(&backup_root) {
            return Err(CoreError::InvalidInput("Backup must be located inside the workspace backups directory".into()));
        }
        Database::verify_file(&candidate)
    }

    pub fn set_document_favorite(&self, id: &str, favorite: bool) -> CoreResult<Document> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        documents::set_favorite(db.connection(), id, favorite)
    }

    pub fn remove_document(&self, id: &str) -> CoreResult<()> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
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

    pub fn save_annotation(
        &self, document_id: &str, page: u32, kind: &str, payload: &serde_json::Value,
    ) -> CoreResult<AnnotationRecord> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::save_annotation(db.connection(), document_id, page, kind, payload)
    }

    pub fn list_annotations(&self, document_id: &str, page: Option<u32>) -> CoreResult<Vec<AnnotationRecord>> {
        let db = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        annotations::list_annotations(db.connection(), document_id, page)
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
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn core_persists_documents_library_annotations_bookmarks_and_settings() {
        let root = std::env::temp_dir().join(format!("pdf-workspace-core-{}", Uuid::new_v4()));
        let core = Core::open(&root).expect("core should initialize");
        let info = core.workspace_info().expect("workspace info should be available");
        assert_eq!(info.schema_version, 2);
        assert!(info.database_path.ends_with("pdf-workspace.sqlite3"));

        let document = core.register_document(
            "C:/Documents/sample.pdf",
            "sample.pdf",
            Some(2048),
            Some(12),
        ).expect("document should register");
        core.mark_document_opened(&document.id, 3, 1.25)
            .expect("document should be marked as opened");
        assert_eq!(core.list_recent_documents(10).unwrap().len(), 1);

        let collection = core.create_collection("Study", Some("School documents"))
            .expect("collection should be created");
        core.add_document_to_collection(&collection.id, &document.id)
            .expect("document should be added to collection");
        assert_eq!(core.list_collections().unwrap()[0].document_count, 1);

        core.save_annotation(&document.id, 2, "pen", &json!({"points":[[0.1,0.2]]}))
            .expect("annotation should be saved");
        assert_eq!(core.list_annotations(&document.id, None).unwrap().len(), 1);

        core.add_bookmark(&document.id, 4, "Important page")
            .expect("bookmark should be created");
        assert_eq!(core.list_bookmarks(&document.id).unwrap().len(), 1);

        core.set_setting("appearance.theme", &json!("dark"))
            .expect("setting should be saved");
        assert_eq!(
            core.get_setting("appearance.theme").unwrap().unwrap().value,
            json!("dark")
        );
        assert_eq!(core.integrity_check().unwrap(), "ok");

        drop(core);
        std::fs::remove_dir_all(root).expect("test workspace should be removable");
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
}
