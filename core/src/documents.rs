use rusqlite::{params, Connection, OptionalExtension};
use std::io::Read;
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};
use crate::models::{Document, RecentDocument};

fn escape_like_query(query: Option<&str>) -> Option<String> {
    query.map(|value| value.replace('!', "!!").replace('%', "!%").replace('_', "!_"))
}

fn map_document(row: &rusqlite::Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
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
    })
}

pub fn register(
    connection: &Connection,
    path: &str,
    file_name: &str,
    file_size: Option<u64>,
    page_count: Option<u32>,
) -> CoreResult<Document> {
    let path = path.trim();
    let file_name = file_name.trim();
    if path.is_empty() || file_name.is_empty() || path.len() > 32_768 || file_name.chars().count() > 255 {
        return Err(CoreError::InvalidInput("Document path must be 1 to 32768 bytes and file name 1 to 255 characters".into()));
    }

    if page_count == Some(0) {
        return Err(CoreError::InvalidInput("Document page count must be positive".into()));
    }

    let now = crate::now_unix();
    connection.execute(
        "INSERT INTO documents(id, path, file_name, file_size, page_count, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(path) DO UPDATE SET
            file_name = excluded.file_name,
            file_size = COALESCE(excluded.file_size, documents.file_size),
            page_count = COALESCE(excluded.page_count, documents.page_count),
            content_hash = CASE
                WHEN excluded.file_size IS NOT NULL
                    AND documents.file_size IS NOT NULL
                    AND excluded.file_size != documents.file_size
                THEN NULL
                ELSE documents.content_hash
            END",
        params![
            Uuid::new_v4().to_string(),
            path,
            file_name,
            file_size.map(|value| value.min(i64::MAX as u64) as i64),
            page_count.map(i64::from),
            now
        ],
    )?;

    connection.query_row(
        "SELECT id, path, file_name, file_size, page_count, added_at, last_opened_at, is_favorite, is_in_library, content_hash
         FROM documents WHERE path = ?1",
        [path],
        map_document,
    ).map_err(Into::into)
}

pub fn get(connection: &Connection, id: &str) -> CoreResult<Option<Document>> {
    Ok(connection.query_row(
        "SELECT id, path, file_name, file_size, page_count, added_at, last_opened_at, is_favorite, is_in_library, content_hash
         FROM documents WHERE id = ?1",
        [id],
        map_document,
    ).optional()?)
}

pub fn list(connection: &Connection, query: Option<&str>, favorites_only: bool) -> CoreResult<Vec<Document>> {
    let mut statement = connection.prepare(
        "SELECT id, path, file_name, file_size, page_count, added_at, last_opened_at, is_favorite, is_in_library, content_hash
         FROM documents
         WHERE (?1 IS NULL OR file_name LIKE '%' || ?1 || '%' ESCAPE '!' OR path LIKE '%' || ?1 || '%' ESCAPE '!')
           AND (?2 = 0 OR is_favorite = 1)
         ORDER BY is_favorite DESC, COALESCE(last_opened_at, added_at) DESC"
    )?;
    let escaped_query = escape_like_query(query);
    let rows = statement.query_map(params![escaped_query, if favorites_only { 1_i64 } else { 0_i64 }], map_document)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn mark_opened(
    connection: &Connection,
    id: &str,
    page: u32,
    zoom: f64,
) -> CoreResult<RecentDocument> {
    if page == 0 || !zoom.is_finite() || zoom <= 0.0 || zoom > 10.0 {
        return Err(CoreError::InvalidInput("Page must be positive and zoom must be between 0 and 10".into()));
    }

    let document = get(connection, id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Requested page exceeds the document page count".into()));
    }

    let now = crate::now_unix();
    let changed = connection.execute(
        "UPDATE documents SET last_opened_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Document '{id}'")));
    }

    connection.execute(
        "INSERT INTO recent_documents(document_id, opened_at, last_page, zoom)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(document_id) DO UPDATE SET
            opened_at = excluded.opened_at,
            last_page = excluded.last_page,
            zoom = excluded.zoom",
        params![id, now, i64::from(page), zoom],
    )?;

    let document = get(connection, id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))?;
    Ok(RecentDocument {
        document,
        opened_at: now,
        last_page: page,
        zoom,
    })
}

pub fn update_position(connection: &Connection, id: &str, page: u32, zoom: f64) -> CoreResult<RecentDocument> {
    if page == 0 || !zoom.is_finite() || zoom <= 0.0 || zoom > 10.0 {
        return Err(CoreError::InvalidInput("Page must be positive and zoom must be between 0 and 10".into()));
    }
    let document = get(connection, id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Requested page exceeds the document page count".into()));
    }

    let changed = connection.execute(
        "UPDATE recent_documents SET last_page = ?2, zoom = ?3 WHERE document_id = ?1",
        params![id, i64::from(page), zoom],
    )?;
    if changed == 0 {
        return mark_opened(connection, id, page, zoom);
    }

    let (opened_at, last_page, saved_zoom): (i64, i64, f64) = connection.query_row(
        "SELECT opened_at, last_page, zoom FROM recent_documents WHERE document_id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    Ok(RecentDocument {
        document,
        opened_at,
        last_page: last_page.max(1) as u32,
        zoom: saved_zoom,
    })
}

pub fn list_recent(connection: &Connection, limit: u32) -> CoreResult<Vec<RecentDocument>> {
    let limit = limit.clamp(1, 500);
    let mut statement = connection.prepare(
        "SELECT d.id, d.path, d.file_name, d.file_size, d.page_count, d.added_at,
                d.last_opened_at, d.is_favorite, d.is_in_library, d.content_hash, r.opened_at, r.last_page, r.zoom
         FROM recent_documents r
         JOIN documents d ON d.id = r.document_id
         ORDER BY r.opened_at DESC LIMIT ?1"
    )?;
    let rows = statement.query_map([i64::from(limit)], |row| {
        Ok(RecentDocument {
            document: map_document(row)?,
            opened_at: row.get(10)?,
            last_page: row.get::<_, i64>(11)?.max(1) as u32,
            zoom: row.get(12)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn relocate(connection: &Connection, id: &str, new_path: &str, new_file_name: &str) -> CoreResult<Document> {
    let new_path = new_path.trim();
    let new_file_name = new_file_name.trim();
    if new_path.is_empty() || new_file_name.is_empty()
        || new_path.len() > 32_768 || new_file_name.chars().count() > 255
    {
        return Err(CoreError::InvalidInput("New path must be 1 to 32768 bytes and file name 1 to 255 characters".into()));
    }
    let resolved = std::path::Path::new(new_path).canonicalize()?;
    if !resolved.is_file()
        || !resolved.extension().and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("pdf"))
    {
        return Err(CoreError::InvalidInput("Relocated document must point to an existing PDF file".into()));
    }
    let mut file = std::fs::File::open(&resolved)?;
    let mut header = [0_u8; 1024];
    let read = file.read(&mut header)?;
    if !header[..read].windows(5).any(|window| window == b"%PDF-") {
        return Err(CoreError::InvalidInput("Relocated file does not contain a PDF header".into()));
    }
    let file_size = std::fs::metadata(&resolved)?.len().min(i64::MAX as u64) as i64;
    let new_path = resolved.to_string_lossy().into_owned();
    let changed = connection.execute(
        "UPDATE documents SET path = ?2, file_name = ?3, file_size = ?4, content_hash = NULL WHERE id = ?1",
        params![id, new_path, new_file_name, file_size],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Document '{id}'")));
    }
    get(connection, id)?.ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))
}

pub fn clear_recent(connection: &Connection) -> CoreResult<()> {
    connection.execute("DELETE FROM recent_documents", [])?;
    connection.execute("UPDATE documents SET last_opened_at = NULL", [])?;
    Ok(())
}

pub fn set_in_library(connection: &Connection, id: &str, in_library: bool) -> CoreResult<Document> {
    let changed = connection.execute(
        "UPDATE documents SET is_in_library = ?2 WHERE id = ?1",
        params![id, if in_library { 1_i64 } else { 0_i64 }],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Document '{id}'")));
    }
    get(connection, id)?.ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))
}

pub fn list_library(connection: &Connection, query: Option<&str>) -> CoreResult<Vec<Document>> {
    let mut statement = connection.prepare(
        "SELECT id, path, file_name, file_size, page_count, added_at, last_opened_at, is_favorite, is_in_library, content_hash
         FROM documents
         WHERE is_in_library = 1
           AND (?1 IS NULL OR file_name LIKE '%' || ?1 || '%' ESCAPE '!' OR path LIKE '%' || ?1 || '%' ESCAPE '!')
         ORDER BY is_favorite DESC, file_name COLLATE NOCASE"
    )?;
    let escaped_query = escape_like_query(query);
    let rows = statement.query_map([escaped_query], map_document)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn set_favorite(connection: &Connection, id: &str, favorite: bool) -> CoreResult<Document> {
    let changed = connection.execute(
        "UPDATE documents SET is_favorite = ?2 WHERE id = ?1",
        params![id, if favorite { 1_i64 } else { 0_i64 }],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Document '{id}'")));
    }
    get(connection, id)?.ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))
}

pub fn set_content_hash(connection: &Connection, id: &str, content_hash: &str) -> CoreResult<Document> {
    let hash = content_hash.trim().to_ascii_lowercase();
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(CoreError::InvalidInput("Document fingerprint must be a SHA-256 hex string".into()));
    }
    let changed = connection.execute(
        "UPDATE documents SET content_hash = ?2 WHERE id = ?1",
        params![id, hash],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Document '{id}'")));
    }
    get(connection, id)?.ok_or_else(|| CoreError::NotFound(format!("Document '{id}'")))
}

pub fn find_by_hash(connection: &Connection, content_hash: &str, exclude_id: Option<&str>) -> CoreResult<Vec<Document>> {
    let mut statement = connection.prepare(
        "SELECT id, path, file_name, file_size, page_count, added_at, last_opened_at, is_favorite, is_in_library, content_hash
         FROM documents
         WHERE content_hash = ?1 AND (?2 IS NULL OR id != ?2)
         ORDER BY is_in_library DESC, added_at DESC"
    )?;
    let rows = statement.query_map(params![content_hash, exclude_id], map_document)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn remove(connection: &Connection, id: &str) -> CoreResult<()> {
    let changed = connection.execute("DELETE FROM documents WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Document '{id}'")));
    }
    Ok(())
}
