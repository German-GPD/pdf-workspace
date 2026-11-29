use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};
use crate::models::{AnnotationRecord, Bookmark};

pub fn save_annotation(
    connection: &Connection,
    document_id: &str,
    page: u32,
    kind: &str,
    payload: &serde_json::Value,
) -> CoreResult<AnnotationRecord> {
    if page == 0 || kind.trim().is_empty() || kind.chars().count() > 40 {
        return Err(CoreError::InvalidInput("Annotation page and kind are required".into()));
    }
    let document = crate::documents::get(connection, document_id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{document_id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Annotation page exceeds the document page count".into()));
    }

    let payload_json = serde_json::to_string(payload)?;
    if payload_json.len() > 5 * 1024 * 1024 {
        return Err(CoreError::InvalidInput("Annotation payload exceeds 5 MiB".into()));
    }

    let now = crate::now_unix();
    let id = Uuid::new_v4().to_string();
    connection.execute(
        "INSERT INTO annotations(id, document_id, page, kind, payload_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, document_id, i64::from(page), kind.trim(), payload_json, now],
    )?;
    Ok(AnnotationRecord {
        id,
        document_id: document_id.to_string(),
        page,
        kind: kind.trim().to_string(),
        payload: payload.clone(),
        created_at: now,
        updated_at: now,
    })
}

pub fn list_annotations(connection: &Connection, document_id: &str, page: Option<u32>) -> CoreResult<Vec<AnnotationRecord>> {
    if crate::documents::get(connection, document_id)?.is_none() {
        return Err(CoreError::NotFound(format!("Document '{document_id}'")));
    }
    if page == Some(0) {
        return Err(CoreError::InvalidInput("Annotation page must be positive".into()));
    }
    let mut statement = connection.prepare(
        "SELECT id, document_id, page, kind, payload_json, created_at, updated_at
         FROM annotations WHERE document_id = ?1 AND (?2 IS NULL OR page = ?2)
         ORDER BY page, created_at"
    )?;
    let rows = statement.query_map(params![document_id, page.map(i64::from)], |row| {
        let json: String = row.get(4)?;
        let payload = serde_json::from_str(&json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
        })?;
        Ok(AnnotationRecord {
            id: row.get(0)?,
            document_id: row.get(1)?,
            page: row.get::<_, i64>(2)?.max(1) as u32,
            kind: row.get(3)?,
            payload,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn update_annotation(
    connection: &Connection,
    id: &str,
    page: u32,
    kind: &str,
    payload: &serde_json::Value,
) -> CoreResult<AnnotationRecord> {
    if page == 0 || kind.trim().is_empty() || kind.chars().count() > 40 {
        return Err(CoreError::InvalidInput("Annotation page and kind are required".into()));
    }
    let existing: Option<String> = connection.query_row(
        "SELECT document_id FROM annotations WHERE id = ?1",
        [id],
        |row| row.get(0),
    ).optional()?;
    let document_id = existing.ok_or_else(|| CoreError::NotFound(format!("Annotation '{id}'")))?;
    let document = crate::documents::get(connection, &document_id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{document_id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Annotation page exceeds the document page count".into()));
    }
    let payload_json = serde_json::to_string(payload)?;
    if payload_json.len() > 5 * 1024 * 1024 {
        return Err(CoreError::InvalidInput("Annotation payload exceeds 5 MiB".into()));
    }
    let changed = connection.execute(
        "UPDATE annotations SET page = ?2, kind = ?3, payload_json = ?4, updated_at = ?5 WHERE id = ?1",
        params![id, i64::from(page), kind.trim(), payload_json, crate::now_unix()],
    )?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Annotation '{id}'")));
    }
    let mut statement = connection.prepare(
        "SELECT id, document_id, page, kind, payload_json, created_at, updated_at FROM annotations WHERE id = ?1"
    )?;
    statement.query_row([id], |row| {
        let json: String = row.get(4)?;
        let payload = serde_json::from_str(&json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(error))
        })?;
        Ok(AnnotationRecord {
            id: row.get(0)?,
            document_id: row.get(1)?,
            page: row.get::<_, i64>(2)?.max(1) as u32,
            kind: row.get(3)?,
            payload,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        })
    }).map_err(Into::into)
}

pub fn delete_annotation(connection: &Connection, id: &str) -> CoreResult<()> {
    let changed = connection.execute("DELETE FROM annotations WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Annotation '{id}'")));
    }
    Ok(())
}

pub fn add_bookmark(connection: &Connection, document_id: &str, page: u32, label: &str) -> CoreResult<Bookmark> {
    let label = label.trim();
    if page == 0 || label.is_empty() || label.chars().count() > 160 {
        return Err(CoreError::InvalidInput("Bookmark needs a positive page and a label of 1 to 160 characters".into()));
    }
    let document = crate::documents::get(connection, document_id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{document_id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Bookmark page exceeds the document page count".into()));
    }
    let id = Uuid::new_v4().to_string();
    let created_at = crate::now_unix();
    connection.execute(
        "INSERT INTO bookmarks(id, document_id, page, label, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, document_id, i64::from(page), label, created_at],
    )?;
    Ok(Bookmark { id, document_id: document_id.to_string(), page, label: label.to_string(), created_at })
}

pub fn list_bookmarks(connection: &Connection, document_id: &str) -> CoreResult<Vec<Bookmark>> {
    if crate::documents::get(connection, document_id)?.is_none() {
        return Err(CoreError::NotFound(format!("Document '{document_id}'")));
    }
    let mut statement = connection.prepare(
        "SELECT id, document_id, page, label, created_at FROM bookmarks WHERE document_id = ?1 ORDER BY page, created_at"
    )?;
    let rows = statement.query_map([document_id], |row| Ok(Bookmark {
        id: row.get(0)?,
        document_id: row.get(1)?,
        page: row.get::<_, i64>(2)?.max(1) as u32,
        label: row.get(3)?,
        created_at: row.get(4)?,
    }))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn delete_bookmark(connection: &Connection, id: &str) -> CoreResult<()> {
    let changed = connection.execute("DELETE FROM bookmarks WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Bookmark '{id}'")));
    }
    Ok(())
}
