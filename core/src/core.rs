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
        let info = workspace::initialize(root.clone()).map_err(CoreError::InvalidInput)?;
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
