
use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountRecord {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: String,
    pub skin_model: String,
    pub created_at: i64,
    pub last_used: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledContent {
    pub instance_id: String,
    pub source: String,
    pub project_id: String,
    pub version_id: String,
    pub kind: String,
    pub file_name: String,
    pub sha1: Option<String>,
    pub download_url: Option<String>,
    pub title: String,
    pub installed_at: i64,
}

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL").ok();
    conn.pragma_update(None, "foreign_keys", "ON").ok();
    init_schema(&conn)?;
    Ok(conn)
}

fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            username TEXT NOT NULL,
            uuid TEXT NOT NULL,
            kind TEXT NOT NULL,
            skin_model TEXT NOT NULL DEFAULT 'classic',
            created_at INTEGER NOT NULL,
            last_used INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS installed_content (
            instance_id TEXT NOT NULL,
            source TEXT NOT NULL,
            project_id TEXT NOT NULL,
            version_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            file_name TEXT NOT NULL,
            sha1 TEXT,
            download_url TEXT,
            title TEXT NOT NULL DEFAULT '',
            installed_at INTEGER NOT NULL,
            PRIMARY KEY (instance_id, file_name)
        );

        CREATE INDEX IF NOT EXISTS idx_content_instance ON installed_content(instance_id);
        "#,
    )?;
    Ok(())
}

pub fn list_accounts(conn: &Connection) -> Result<Vec<AccountRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, username, uuid, kind, skin_model, created_at, last_used
         FROM accounts ORDER BY last_used DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(AccountRecord {
            id: row.get(0)?,
            username: row.get(1)?,
            uuid: row.get(2)?,
            kind: row.get(3)?,
            skin_model: row.get(4)?,
            created_at: row.get(5)?,
            last_used: row.get(6)?,
        })
    })?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

pub fn get_account(conn: &Connection, id: &str) -> Result<Option<AccountRecord>> {
    let account = conn
        .query_row(
            "SELECT id, username, uuid, kind, skin_model, created_at, last_used
             FROM accounts WHERE id = ?1",
            params![id],
            |row| {
                Ok(AccountRecord {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    uuid: row.get(2)?,
                    kind: row.get(3)?,
                    skin_model: row.get(4)?,
                    created_at: row.get(5)?,
                    last_used: row.get(6)?,
                })
            },
        )
        .optional()?;
    Ok(account)
}

pub fn upsert_account(conn: &Connection, account: &AccountRecord) -> Result<()> {
    conn.execute(
        "INSERT INTO accounts (id, username, uuid, kind, skin_model, created_at, last_used)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET
            username = excluded.username,
            uuid = excluded.uuid,
            kind = excluded.kind,
            skin_model = excluded.skin_model,
            last_used = excluded.last_used",
        params![
            account.id,
            account.username,
            account.uuid,
            account.kind,
            account.skin_model,
            account.created_at,
            account.last_used,
        ],
    )?;
    Ok(())
}

pub fn touch_account(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        "UPDATE accounts SET last_used = ?2 WHERE id = ?1",
        params![id, chrono::Utc::now().timestamp()],
    )?;
    Ok(())
}

pub fn remove_account(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn record_content(conn: &Connection, item: &InstalledContent) -> Result<()> {
    conn.execute(
        "INSERT INTO installed_content
         (instance_id, source, project_id, version_id, kind, file_name, sha1, download_url, title, installed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(instance_id, file_name) DO UPDATE SET
            source = excluded.source,
            project_id = excluded.project_id,
            version_id = excluded.version_id,
            kind = excluded.kind,
            sha1 = excluded.sha1,
            download_url = excluded.download_url,
            title = excluded.title,
            installed_at = excluded.installed_at",
        params![
            item.instance_id,
            item.source,
            item.project_id,
            item.version_id,
            item.kind,
            item.file_name,
            item.sha1,
            item.download_url,
            item.title,
            item.installed_at,
        ],
    )?;
    Ok(())
}

pub fn list_content(conn: &Connection, instance_id: &str) -> Result<Vec<InstalledContent>> {
    let mut stmt = conn.prepare(
        "SELECT instance_id, source, project_id, version_id, kind, file_name, sha1, download_url, title, installed_at
         FROM installed_content WHERE instance_id = ?1 ORDER BY installed_at DESC",
    )?;
    let rows = stmt.query_map(params![instance_id], |row| {
        Ok(InstalledContent {
            instance_id: row.get(0)?,
            source: row.get(1)?,
            project_id: row.get(2)?,
            version_id: row.get(3)?,
            kind: row.get(4)?,
            file_name: row.get(5)?,
            sha1: row.get(6)?,
            download_url: row.get(7)?,
            title: row.get(8)?,
            installed_at: row.get(9)?,
        })
    })?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row?);
    }
    Ok(result)
}

pub fn remove_content(conn: &Connection, instance_id: &str, file_name: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM installed_content WHERE instance_id = ?1 AND file_name = ?2",
        params![instance_id, file_name],
    )?;
    Ok(())
}

pub fn remove_instance_content(conn: &Connection, instance_id: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM installed_content WHERE instance_id = ?1",
        params![instance_id],
    )?;
    Ok(())
}

pub fn find_content_by_sha1(
    conn: &Connection,
    instance_id: &str,
    sha1: &str,
) -> Result<Option<InstalledContent>> {
    let item = conn
        .query_row(
            "SELECT instance_id, source, project_id, version_id, kind, file_name, sha1, download_url, title, installed_at
             FROM installed_content WHERE instance_id = ?1 AND sha1 = ?2",
            params![instance_id, sha1],
            |row| {
                Ok(InstalledContent {
                    instance_id: row.get(0)?,
                    source: row.get(1)?,
                    project_id: row.get(2)?,
                    version_id: row.get(3)?,
                    kind: row.get(4)?,
                    file_name: row.get(5)?,
                    sha1: row.get(6)?,
                    download_url: row.get(7)?,
                    title: row.get(8)?,
                    installed_at: row.get(9)?,
                })
            },
        )
        .optional()?;
    Ok(item)
}
