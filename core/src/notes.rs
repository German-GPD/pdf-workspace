use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};
use crate::models::Note;

fn validate_text(title: &str, content: &str) -> CoreResult<()> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 160 {
        return Err(CoreError::InvalidInput("Note title must contain 1 to 160 characters".into()));
    }
    if content.len() > 1024 * 1024 {
        return Err(CoreError::InvalidInput("Note content exceeds 1 MiB".into()));
    }
    Ok(())
}

pub fn create(
    connection: &Connection,
    document_id: &str,
    page: u32,
    title: &str,
    content: &str,
) -> CoreResult<Note> {
    if page == 0 {
        return Err(CoreError::InvalidInput("Note page must be positive".into()));
    }
    let document = crate::documents::get(connection, document_id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{document_id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Note page exceeds the document page count".into()));
    }
    validate_text(title, content)?;

    let id = Uuid::new_v4().to_string();
    let now = crate::now_unix();
    connection.execute(
        "INSERT INTO notes(id, document_id, page, title, content, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, document_id, i64::from(page), title.trim(), content, now],
    )?;
    Ok(Note {
        id,
        document_id: document_id.to_string(),
        page,
        title: title.trim().to_string(),
        content: content.to_string(),
        created_at: now,
        updated_at: now,
    })
}

pub fn update(
    connection: &Connection,
    id: &str,
    page: u32,
    title: &str,
    content: &str,
) -> CoreResult<Note> {
    if page == 0 {
        return Err(CoreError::InvalidInput("Note page must be positive".into()));
    }
    validate_text(title, content)?;
    let document_id: Option<String> = connection.query_row(
        "SELECT document_id FROM notes WHERE id = ?1",
        [id],
        |row| row.get(0),
    ).optional()?;
    let document_id = document_id.ok_or_else(|| CoreError::NotFound(format!("Note '{id}'")))?;
    let document = crate::documents::get(connection, &document_id)?
        .ok_or_else(|| CoreError::NotFound(format!("Document '{document_id}'")))?;
    if document.page_count.is_some_and(|total| page > total) {
        return Err(CoreError::InvalidInput("Note page exceeds the document page count".into()));
    }

    let updated_at = crate::now_unix();
    connection.execute(
        "UPDATE notes SET page = ?2, title = ?3, content = ?4, updated_at = ?5 WHERE id = ?1",
        params![id, i64::from(page), title.trim(), content, updated_at],
    )?;
    get(connection, id)?.ok_or_else(|| CoreError::NotFound(format!("Note '{id}'")))
}

pub fn get(connection: &Connection, id: &str) -> CoreResult<Option<Note>> {
    Ok(connection.query_row(
        "SELECT id, document_id, page, title, content, created_at, updated_at FROM notes WHERE id = ?1",
        [id],
        |row| Ok(Note {
            id: row.get(0)?,
            document_id: row.get(1)?,
            page: row.get::<_, i64>(2)?.max(1) as u32,
            title: row.get(3)?,
            content: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        }),
    ).optional()?)
}

pub fn list(connection: &Connection, document_id: &str) -> CoreResult<Vec<Note>> {
    if crate::documents::get(connection, document_id)?.is_none() {
        return Err(CoreError::NotFound(format!("Document '{document_id}'")));
    }
    let mut statement = connection.prepare(
        "SELECT id, document_id, page, title, content, created_at, updated_at
         FROM notes WHERE document_id = ?1 ORDER BY page, updated_at DESC"
    )?;
    let rows = statement.query_map([document_id], |row| Ok(Note {
        id: row.get(0)?,
        document_id: row.get(1)?,
        page: row.get::<_, i64>(2)?.max(1) as u32,
        title: row.get(3)?,
        content: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    }))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn delete(connection: &Connection, id: &str) -> CoreResult<()> {
    let changed = connection.execute("DELETE FROM notes WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Note '{id}'")));
    }
    Ok(())
}
