use rusqlite::{Connection, OptionalExtension};
use std::path::Path;
use std::time::Duration;

use crate::error::{CoreError, CoreResult};

const CURRENT_SCHEMA_VERSION: i64 = 5;

fn foreign_key_violation(connection: &Connection) -> CoreResult<Option<String>> {
    let mut statement = connection.prepare("PRAGMA foreign_key_check")?;
    let mut rows = statement.query([])?;
    if let Some(row) = rows.next()? {
        let table: String = row.get(0)?;
        let row_id: Option<i64> = row.get(1)?;
        let parent: String = row.get(2)?;
        let constraint: i64 = row.get(3)?;
        return Ok(Some(format!(
            "Foreign key violation in table '{table}' (row {row_id:?}, parent '{parent}', constraint {constraint})"
        )));
    }
    Ok(None)
}

fn validate_backup_connection(connection: &Connection) -> CoreResult<String> {
    let integrity: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Ok(integrity);
    }

    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version < 1 || version > CURRENT_SCHEMA_VERSION {
        return Err(CoreError::InvalidInput(format!("Unsupported backup schema version {version}")));
    }
    let (count, minimum, maximum): (i64, Option<i64>, Option<i64>) = connection.query_row(
        "SELECT COUNT(*), MIN(version), MAX(version) FROM schema_migrations",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if count != version || minimum != Some(1) || maximum != Some(version) {
        return Err(CoreError::InvalidInput("Backup migration history is inconsistent".into()));
    }
    if let Some(violation) = foreign_key_violation(connection)? {
        return Ok(violation);
    }
    Ok("ok".into())
}

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: &Path) -> CoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;

        // Migrations must reject a future schema before persistent database
        // settings such as journal_mode are changed.
        let mut database = Self { connection };
        database.migrate()?;
        database.connection.pragma_update(None, "journal_mode", "WAL")?;
        database.connection.pragma_update(None, "synchronous", "NORMAL")?;
        Ok(database)
    }

    pub fn in_memory() -> CoreResult<Self> {
        let connection = Connection::open_in_memory()?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let mut database = Self { connection };
        database.migrate()?;
        Ok(database)
    }

    fn migrate(&mut self) -> CoreResult<()> {
        // Read and reject newer databases before creating tables or changing
        // metadata. An older core must leave a future schema untouched.
        let version: i64 = self.connection.pragma_query_value(
            None,
            "user_version",
            |row| row.get(0),
        )?;

        if version > CURRENT_SCHEMA_VERSION {
            return Err(CoreError::InvalidInput(format!(
                "Database schema version {version} is newer than supported version {CURRENT_SCHEMA_VERSION}"
            )));
        }

        self.connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at INTEGER NOT NULL
            );"
        )?;

        if version < 1 {
            let tx = self.connection.transaction()?;
            tx.execute_batch(
                "CREATE TABLE documents (
                    id TEXT PRIMARY KEY NOT NULL,
                    path TEXT NOT NULL UNIQUE,
                    file_name TEXT NOT NULL,
                    file_size INTEGER,
                    page_count INTEGER,
                    added_at INTEGER NOT NULL,
                    last_opened_at INTEGER,
                    is_favorite INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1))
                );

                CREATE TABLE recent_documents (
                    document_id TEXT PRIMARY KEY NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                    opened_at INTEGER NOT NULL,
                    last_page INTEGER NOT NULL DEFAULT 1 CHECK (last_page >= 1),
                    zoom REAL NOT NULL DEFAULT 1.0 CHECK (zoom > 0)
                );

                CREATE TABLE collections (
                    id TEXT PRIMARY KEY NOT NULL,
                    name TEXT NOT NULL COLLATE NOCASE UNIQUE,
                    description TEXT,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                );

                CREATE TABLE collection_documents (
                    collection_id TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
                    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                    added_at INTEGER NOT NULL,
                    PRIMARY KEY (collection_id, document_id)
                );

                CREATE TABLE bookmarks (
                    id TEXT PRIMARY KEY NOT NULL,
                    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                    page INTEGER NOT NULL CHECK (page >= 1),
                    label TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE annotations (
                    id TEXT PRIMARY KEY NOT NULL,
                    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                    page INTEGER NOT NULL CHECK (page >= 1),
                    kind TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                );

                CREATE TABLE settings (
                    key TEXT PRIMARY KEY NOT NULL,
                    value_json TEXT NOT NULL,
                    updated_at INTEGER NOT NULL
                );"
            )?;
            tx.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES (1, ?1)",
                [crate::now_unix()],
            )?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }

        let version: i64 = self.connection.pragma_query_value(
            None,
            "user_version",
            |row| row.get(0),
        )?;

        if version < 2 {
            let tx = self.connection.transaction()?;
            tx.execute_batch(
                "CREATE INDEX idx_documents_last_opened ON documents(last_opened_at DESC);
                 CREATE INDEX idx_recent_opened ON recent_documents(opened_at DESC);
                 CREATE INDEX idx_bookmarks_document_page ON bookmarks(document_id, page);
                 CREATE INDEX idx_annotations_document_page ON annotations(document_id, page);
                 CREATE INDEX idx_collection_documents_document ON collection_documents(document_id);"
            )?;
            tx.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES (2, ?1)",
                [crate::now_unix()],
            )?;
            tx.pragma_update(None, "user_version", 2)?;
            tx.commit()?;
        }

        let version: i64 = self.connection.pragma_query_value(
            None,
            "user_version",
            |row| row.get(0),
        )?;

        if version < 3 {
            let tx = self.connection.transaction()?;
            tx.execute_batch(
                "ALTER TABLE documents ADD COLUMN is_in_library INTEGER NOT NULL DEFAULT 0 CHECK (is_in_library IN (0, 1));
                 CREATE INDEX idx_documents_library ON documents(is_in_library, file_name COLLATE NOCASE);"
            )?;
            tx.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES (3, ?1)",
                [crate::now_unix()],
            )?;
            tx.pragma_update(None, "user_version", 3)?;
            tx.commit()?;
        }

        let version: i64 = self.connection.pragma_query_value(
            None,
            "user_version",
            |row| row.get(0),
        )?;

        if version < 4 {
            let tx = self.connection.transaction()?;
            tx.execute_batch(
                "CREATE TABLE notes (
                    id TEXT PRIMARY KEY NOT NULL,
                    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                    page INTEGER NOT NULL CHECK (page >= 1),
                    title TEXT NOT NULL,
                    content TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                );
                CREATE INDEX idx_notes_document_page ON notes(document_id, page);"
            )?;
            tx.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES (4, ?1)",
                [crate::now_unix()],
            )?;
            tx.pragma_update(None, "user_version", 4)?;
            tx.commit()?;
        }

        let version: i64 = self.connection.pragma_query_value(
            None,
            "user_version",
            |row| row.get(0),
        )?;

        if version < 5 {
            let tx = self.connection.transaction()?;
            tx.execute_batch(
                "ALTER TABLE documents ADD COLUMN content_hash TEXT;
                 CREATE INDEX idx_documents_content_hash ON documents(content_hash);"
            )?;
            tx.execute(
                "INSERT INTO schema_migrations(version, applied_at) VALUES (5, ?1)",
                [crate::now_unix()],
            )?;
            tx.pragma_update(None, "user_version", 5)?;
            tx.commit()?;
        }

        let final_version: i64 = self.connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let (migration_count, minimum_version, maximum_version): (i64, Option<i64>, Option<i64>) = self.connection.query_row(
            "SELECT COUNT(*), MIN(version), MAX(version) FROM schema_migrations",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        if final_version != CURRENT_SCHEMA_VERSION
            || migration_count != CURRENT_SCHEMA_VERSION
            || minimum_version != Some(1)
            || maximum_version != Some(final_version)
        {
            return Err(CoreError::InvalidInput(
                "Database migration history is inconsistent with its schema version".into(),
            ));
        }

        Ok(())
    }

    pub fn schema_version(&self) -> CoreResult<i64> {
        Ok(self.connection.pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn connection_mut(&mut self) -> &mut Connection {
        &mut self.connection
    }

    pub fn transaction<T>(&mut self, operation: impl FnOnce(&rusqlite::Transaction<'_>) -> CoreResult<T>) -> CoreResult<T> {
        let transaction = self.connection.transaction()?;
        let result = operation(&transaction)?;
        transaction.commit()?;
        Ok(result)
    }

    pub fn backup_to(&self, destination: &Path) -> CoreResult<()> {
        if destination.exists() {
            return Err(CoreError::InvalidInput("Backup destination already exists".into()));
        }
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let destination = destination.to_string_lossy().into_owned();
        self.connection.execute("VACUUM INTO ?1", [&destination])?;
        Ok(())
    }

    pub fn restore_from(&mut self, source_path: &Path) -> CoreResult<()> {
        let source = Connection::open_with_flags(
            source_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let verification = validate_backup_connection(&source)?;
        if verification != "ok" {
            return Err(CoreError::InvalidInput(format!("Backup verification failed: {verification}")));
        }

        {
            let backup = rusqlite::backup::Backup::new(&source, &mut self.connection)?;
            backup.run_to_completion(64, Duration::from_millis(50), None)?;
        }

        self.connection.pragma_update(None, "foreign_keys", "ON")?;
        self.connection.pragma_update(None, "journal_mode", "WAL")?;
        self.connection.pragma_update(None, "synchronous", "NORMAL")?;
        self.migrate()?;
        let integrity = self.integrity_check()?;
        if integrity != "ok" {
            return Err(CoreError::InvalidInput(format!(
                "Restored database failed post-migration integrity check: {integrity}"
            )));
        }
        Ok(())
    }

    pub fn verify_file(path: &Path) -> CoreResult<String> {
        let connection = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        validate_backup_connection(&connection)
    }

    pub fn integrity_check(&self) -> CoreResult<String> {
        let result: String = self.connection.query_row(
            "PRAGMA integrity_check",
            [],
            |row| row.get(0),
        )?;
        if result != "ok" {
            return Ok(result);
        }
        Ok(foreign_key_violation(&self.connection)?.unwrap_or_else(|| "ok".into()))
    }

    pub fn setting_json(&self, key: &str) -> CoreResult<Option<String>> {
        Ok(self.connection.query_row(
            "SELECT value_json FROM settings WHERE key = ?1",
            [key],
            |row| row.get(0),
        ).optional()?)
    }
}


#[cfg(test)]
mod tests {
    use super::Database;
    use rusqlite::Connection;

    #[test]
    fn rejects_newer_schema_without_creating_migration_table() {
        let path = std::env::temp_dir().join(format!(
            "pdf-workspace-future-schema-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        {
            let connection = Connection::open(&path).unwrap();
            connection.pragma_update(None, "user_version", super::CURRENT_SCHEMA_VERSION + 1).unwrap();
        }

        assert!(Database::open(&path).is_err());

        let connection = Connection::open(&path).unwrap();
        let migration_table_exists: bool = connection.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM sqlite_master
                WHERE type = 'table' AND name = 'schema_migrations'
            )",
            [],
            |row| row.get(0),
        ).unwrap();
        let version: i64 = connection.pragma_query_value(
            None,
            "user_version",
            |row| row.get(0),
        ).unwrap();
        let journal_mode: String = connection.pragma_query_value(
            None,
            "journal_mode",
            |row| row.get(0),
        ).unwrap();

        assert!(!migration_table_exists);
        assert_eq!(version, super::CURRENT_SCHEMA_VERSION + 1);
        assert_eq!(journal_mode.to_ascii_lowercase(), "delete");

        drop(connection);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn upgrades_schema_version_four_to_five() {
        let path = std::env::temp_dir().join(format!(
            "pdf-workspace-schema-upgrade-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        {
            let _database = Database::open(&path).unwrap();
        }
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch(
            "DROP INDEX IF EXISTS idx_documents_content_hash;
             ALTER TABLE documents DROP COLUMN content_hash;
             DELETE FROM schema_migrations WHERE version = 5;
             PRAGMA user_version = 4;"
        ).unwrap();
        drop(connection);

        let database = Database::open(&path).unwrap();
        assert_eq!(database.schema_version().unwrap(), 5);
        drop(database);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn integrity_check_reports_foreign_key_violations() {
        let database = Database::in_memory().unwrap();
        database.connection().pragma_update(None, "foreign_keys", "OFF").unwrap();
        database.connection().execute(
            "INSERT INTO collection_documents(collection_id, document_id, added_at)
             VALUES ('missing-collection', 'missing-document', 1)",
            [],
        ).unwrap();

        let status = database.integrity_check().unwrap();
        assert!(status.starts_with("Foreign key violation"));
    }

    #[test]
    fn rejects_inconsistent_schema_migration_history() {
        let path = std::env::temp_dir().join(format!(
            "pdf-workspace-invalid-schema-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        {
            let _database = Database::open(&path).unwrap();
        }
        let connection = Connection::open(&path).unwrap();
        connection.execute("DELETE FROM schema_migrations WHERE version = 3", []).unwrap();
        drop(connection);

        assert!(Database::open(&path).is_err());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }
}
