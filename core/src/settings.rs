use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{CoreError, CoreResult};
use crate::models::Setting;

pub fn set(connection: &Connection, key: &str, value: &serde_json::Value) -> CoreResult<Setting> {
    let key = key.trim();
    if key.is_empty() || key.len() > 120 {
        return Err(CoreError::InvalidInput("Setting key must contain 1 to 120 bytes".into()));
    }
    let value_json = serde_json::to_string(value)?;
    if value_json.len() > 1024 * 1024 {
        return Err(CoreError::InvalidInput("Setting value exceeds 1 MiB".into()));
    }
    let updated_at = crate::now_unix();
    connection.execute(
        "INSERT INTO settings(key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        params![key, value_json, updated_at],
    )?;
    Ok(Setting { key: key.to_string(), value: value.clone(), updated_at })
}

pub fn get(connection: &Connection, key: &str) -> CoreResult<Option<Setting>> {
    let key = key.trim();
    if key.is_empty() || key.len() > 120 {
        return Err(CoreError::InvalidInput("Setting key must contain 1 to 120 bytes".into()));
    }
    let row: Option<(String, i64)> = connection.query_row(
        "SELECT value_json, updated_at FROM settings WHERE key = ?1",
        [key],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;

    row.map(|(json, updated_at)| {
        Ok(Setting {
            key: key.to_string(),
            value: serde_json::from_str(&json)?,
            updated_at,
        })
    }).transpose()
}

pub fn list(connection: &Connection) -> CoreResult<Vec<Setting>> {
    let mut statement = connection.prepare("SELECT key, value_json, updated_at FROM settings ORDER BY key")?;
    let rows = statement.query_map([], |row| {
        let json: String = row.get(1)?;
        let value = serde_json::from_str(&json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(error))
        })?;
        Ok(Setting { key: row.get(0)?, value, updated_at: row.get(2)? })
    })?;
    rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
}

pub fn remove(connection: &Connection, key: &str) -> CoreResult<()> {
    let key = key.trim();
    if key.is_empty() || key.len() > 120 {
        return Err(CoreError::InvalidInput("Setting key must contain 1 to 120 bytes".into()));
    }
    let changed = connection.execute("DELETE FROM settings WHERE key = ?1", [key])?;
    if changed == 0 {
        return Err(CoreError::NotFound(format!("Setting '{key}'")));
    }
    Ok(())
}
