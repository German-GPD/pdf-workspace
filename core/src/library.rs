use rusqlite::{params, Connection};
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};
use crate::models::Collection;

pub fn create_collection(connection: &Connection, name: &str, description: Option<&str>) -> CoreResult<Collection> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(CoreError::InvalidInput("Collection name must contain 1 to 80 characters".into()));
    }
    let description = description.map(str::trim).filter(|value| !value.is_empty());
    if description.is_some_and(|value| value.chars().count() > 2_000) {
        return Err(CoreError::InvalidInput("Collection description must not exceed 2000 characters".into()));
    }
    let now = crate::now_unix();
    let id = Uuid::new_v4().to_string();
    connection.execute(
        "INSERT INTO collections(id, name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![id, name, description, now],
    )?;
    get_collection(connection, &id)?.ok_or_else(|| CoreError::NotFound(format!("Collection '{id}'")))
}

pub fn get_collection(connection: &Connection, id: &str) -> CoreResult<Option<Collection>> {
    let mut statement = connection.prepare(
        "SELECT c.id, c.name, c.description, c.created_at, c.updated_at,
                COUNT(cd.document_id)
         FROM collections c LEFT JOIN collection_documents cd ON cd.collection_id = c.id
         WHERE c.id = ?1 GROUP BY c.id"
    )?;
    let mut rows = statement.query([id])?;
    match rows.next()? {
        Some(row) => Ok(Some(Collection {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            created_at: row.get(3)?,
            updated_at: row.get(4)?,
            document_count: row.get::<_, i64>(5)?.max(0) as u64,
        })),
        None => Ok(None),
    }
}

pub fn list_collections(connection: &Connection) -> CoreResult<Vec<Collection>> {
    let mut statement = connection.prepare(
        "SELECT c.id, c.name, c.description, c.created_at, c.updated_at,
                COUNT(cd.document_id)
         FROM collections c LEFT JOIN collection_documents cd ON cd.collection_id = c.id
         GROUP BY c.id ORDER BY c.name COLLATE NOCASE"
    )?;
    let rows = statement.query_map([], |row| Ok(Collection {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        document_count: row.get::<_, i64>(5)?.max(0) as u64,
    }))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn update_collection(
    connection: &Connection,
    id: &str,
    name: &str,
    description: Option<&str>,
) -> CoreResult<Collection> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(CoreError::InvalidInput("Collection name must contain 1 to 80 characters".into()));
    }
    let description = description.map(str::trim).filter(|value| !value.is_empty());
    if description.is_some_and(|value| value.chars().count() > 2_000) {
        return Err(CoreError::InvalidInput("Collection description must not exceed 2000 characters".into()));
    }
    let changed = connection.execute(
        "UPDATE collections SET name = ?2, description = ?3, updated_at = ?4 WHERE id = ?1",
        params![id, name, description, crate::now_unix()],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Collection '{id}'")));
    }
    get_collection(connection, id)?.ok_or_else(|| CoreError::NotFound(format!("Collection '{id}'")))
}

pub fn list_collection_documents(connection: &Connection, collection_id: &str) -> CoreResult<Vec<crate::models::Document>> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM collections WHERE id = ?1)",
        [collection_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(CoreError::NotFound(format!("Collection '{collection_id}'")));
    }

    let mut statement = connection.prepare(
        "SELECT d.id, d.path, d.file_name, d.file_size, d.page_count, d.added_at,
                d.last_opened_at, d.is_favorite, d.is_in_library, d.content_hash
         FROM collection_documents cd
         JOIN documents d ON d.id = cd.document_id
         WHERE cd.collection_id = ?1
         ORDER BY cd.added_at DESC"
    )?;
    let rows = statement.query_map([collection_id], |row| Ok(crate::models::Document {
        id: row.get(0)?,
        path: row.get(1)?,
        file_name: row.get(2)?,
        file_size: row.get::<_, Option<i64>>(3)?.map(|value| value.max(0) as u64),
        page_count: row.get::<_, Option<i64>>(4)?.map(|value| value.max(0) as u32),
        added_at: row.get(5)?,
        last_opened_at: row.get(6)?,
        is_favorite: row.get::<_, i64>(7)? != 0,
        is_in_library: row.get::<_, i64>(8)? != 0,
        content_hash: row.get(9)?,
    }))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn add_document(connection: &Connection, collection_id: &str, document_id: &str) -> CoreResult<()> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM collections WHERE id = ?1) AND EXISTS(SELECT 1 FROM documents WHERE id = ?2)",
        params![collection_id, document_id],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(CoreError::NotFound("Collection or document does not exist".into()));
    }
    connection.execute(
        "INSERT OR IGNORE INTO collection_documents(collection_id, document_id, added_at) VALUES (?1, ?2, ?3)",
        params![collection_id, document_id, crate::now_unix()],
    )?;
    Ok(())
}

pub fn remove_document(connection: &Connection, collection_id: &str, document_id: &str) -> CoreResult<()> {
    connection.execute(
        "DELETE FROM collection_documents WHERE collection_id = ?1 AND document_id = ?2",
        params![collection_id, document_id],
    )?;
    Ok(())
}

pub fn delete_collection(connection: &Connection, id: &str) -> CoreResult<()> {
    let changed = connection.execute("DELETE FROM collections WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Collection '{id}'")));
    }
    Ok(())
}
