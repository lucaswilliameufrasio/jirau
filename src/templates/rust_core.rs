use super::{TemplateContext, versions};

pub fn core_cargo_toml(ctx: &TemplateContext) -> String {
    let mut deps = format!(
        "serde = {{ version = \"{serde}\", features = [\"derive\"] }}\nthiserror = \"{thiserror}\"",
        serde = versions::SERDE,
        thiserror = versions::THISERROR
    );
    if ctx.storage == "sqlite" {
        deps.push_str(&format!(
            "\ndbm-sqlite = {{ git = \"https://github.com/lucaswilliameufrasio/dbm-sqlite\", rev = \"{}\" }}",
            versions::DBM_SQLITE_REV
        ));
    }

    format!(
        r#"[package]
name = "{slug}-core"
version = "0.1.0"
edition = "{edition}"

[dependencies]
{deps}
"#,
        slug = ctx.slug,
        edition = versions::RUST_EDITION,
        deps = deps
    )
}

pub fn core_lib_rs(ctx: &TemplateContext) -> String {
    let sqlite_code = if ctx.storage == "sqlite" {
        r#"
const KV_MIGRATIONS: &[dbm_sqlite::Migration<'static>] = &[dbm_sqlite::Migration {
    version: "20261115000000000001",
    sql: "CREATE TABLE IF NOT EXISTS kv_store (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
)",
}];

pub struct StorageEngine {
    database: Option<dbm_sqlite::Database>,
    scratch: Option<std::path::PathBuf>,
}

impl StorageEngine {
    // O journal precisa de um arquivo. O diretório some quando o engine cai.
    pub fn in_memory() -> Result<Self, CoreError> {
        let directory = scratch_directory();
        std::fs::create_dir_all(&directory)
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        let path = directory.join("app.sqlite");
        let Some(path) = path.to_str() else {
            let _ = std::fs::remove_dir_all(&directory);
            return Err(CoreError::StorageError(
                "caminho do arquivo temporário não é unicode".to_string(),
            ));
        };
        match Self::open(path) {
            Ok(mut engine) => {
                engine.scratch = Some(directory);
                Ok(engine)
            }
            Err(err) => {
                let _ = std::fs::remove_dir_all(&directory);
                Err(err)
            }
        }
    }

    pub fn open(path: &str) -> Result<Self, CoreError> {
        let path = resolved_database_path(path).map_err(CoreError::StorageError)?;
        let database = dbm_sqlite::Database::open(&path, KV_MIGRATIONS)
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        Ok(Self {
            database: Some(database),
            scratch: None,
        })
    }

    fn connection(&self) -> Result<dbm_sqlite::ConnectionGuard<'_>, CoreError> {
        let database = self
            .database
            .as_ref()
            .ok_or_else(|| CoreError::StorageError("a conexão já foi encerrada".to_string()))?;
        database
            .connection()
            .map_err(|err| CoreError::StorageError(err.to_string()))
    }

    pub fn set_item(&self, key: &str, value: &str) -> Result<(), CoreError> {
        let connection = self.connection()?;
        connection
            .execute(
                "INSERT INTO kv_store (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [key, value],
            )
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        Ok(())
    }

    pub fn get_item(&self, key: &str) -> Result<Option<String>, CoreError> {
        let connection = self.connection()?;
        let mut statement = connection
            .prepare("SELECT value FROM kv_store WHERE key = ?1")
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        let mut rows = statement
            .query([key])
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        if let Some(row) = rows
            .next()
            .map_err(|err| CoreError::StorageError(err.to_string()))?
        {
            let value: String = row
                .get(0)
                .map_err(|err| CoreError::StorageError(err.to_string()))?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    pub fn list_items(&self) -> Result<Vec<(String, String)>, CoreError> {
        let connection = self.connection()?;
        let mut statement = connection
            .prepare("SELECT key, value FROM kv_store ORDER BY key")
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(|err| CoreError::StorageError(err.to_string()))?);
        }
        Ok(result)
    }

    pub fn delete_item(&self, key: &str) -> Result<bool, CoreError> {
        let connection = self.connection()?;
        let count = connection
            .execute("DELETE FROM kv_store WHERE key = ?1", [key])
            .map_err(|err| CoreError::StorageError(err.to_string()))?;
        Ok(count > 0)
    }
}

impl Drop for StorageEngine {
    fn drop(&mut self) {
        self.database.take();
        if let Some(directory) = self.scratch.take() {
            let _ = std::fs::remove_dir_all(directory);
        }
    }
}

/// O `dbm-sqlite` recusa um caminho que atravessa um symlink. No Apple, `/var` é um.
fn resolved_database_path(path: &str) -> Result<String, String> {
    let path = std::path::Path::new(path);
    let name = path
        .file_name()
        .ok_or_else(|| "caminho sem nome de arquivo".to_string())?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => std::path::Path::new("."),
    };
    let parent = parent.canonicalize().map_err(|err| err.to_string())?;
    parent
        .join(name)
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| "caminho não é unicode".to_string())
}

fn scratch_directory() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "jirau-scratch-{}-{}-{}",
        std::process::id(),
        n,
        nanos
    ))
}

"#
    } else {
        ""
    };

    let sqlite_test = if ctx.storage == "sqlite" {
        r#"
    #[test]
    fn test_sqlite_storage() {
        let store = StorageEngine::in_memory().expect("deve abrir in-memory");
        assert_eq!(store.get_item("chave").unwrap(), None);

        store.set_item("chave", "valor1").unwrap();
        assert_eq!(store.get_item("chave").unwrap(), Some("valor1".into()));

        store.set_item("chave", "valor2").unwrap();
        assert_eq!(store.get_item("chave").unwrap(), Some("valor2".into()));

        let items = store.list_items().unwrap();
        assert_eq!(items, vec![("chave".into(), "valor2".into())]);

        assert!(store.delete_item("chave").unwrap());
        assert_eq!(store.get_item("chave").unwrap(), None);
    }

    #[test]
    fn test_sqlite_reopen_keeps_the_row() {
        let directory = std::env::temp_dir().join(format!(
            "jirau-reopen-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&directory).expect("scratch");
        let path = directory.join("app.sqlite");
        let path = path.to_str().expect("unicode path");
        {
            let store = StorageEngine::open(path).expect("open");
            store.set_item("chave", "valor1").expect("set");
        }
        let store = StorageEngine::open(path).expect("reopen");
        assert_eq!(store.get_item("chave").expect("get"), Some("valor1".into()));
        drop(store);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[cfg(unix)]
    #[test]
    fn test_sqlite_open_through_a_symlink_directory() {
        let directory = scratch_directory();
        std::fs::create_dir_all(&directory).expect("scratch");
        let real = directory.join("real");
        std::fs::create_dir_all(&real).expect("real");
        let link = directory.join("link");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        let path = link.join("app.sqlite");
        let path = path.to_str().expect("unicode path");
        {
            let store = StorageEngine::open(path).expect("open");
            store.set_item("chave", "valor").expect("set");
        }
        let store = StorageEngine::open(path).expect("reopen");
        assert_eq!(store.get_item("chave").expect("get"), Some("valor".into()));
        drop(store);
        let _ = std::fs::remove_dir_all(&directory);
    }
"#
    } else {
        ""
    };

    let storage_error_variant = if ctx.storage == "sqlite" {
        r#"    #[error("Erro de persistência: {0}")]
    StorageError(String),"#
    } else {
        ""
    };

    format!(
        r#"use serde::{{Deserialize, Serialize}};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {{
    #[error("O valor não pode ser negativo")]
    NegativeValue,
    #[error("O título não pode ser vazio")]
    EmptyTitle,
{storage_error_variant}
}}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppState {{
    pub counter: i32,
    pub title: String,
}}

impl Default for AppState {{
    fn default() -> Self {{
        Self {{
            counter: 0,
            title: "Jirau Native App".to_string(),
        }}
    }}
}}

pub struct StateEngine {{
    state: AppState,
}}

impl StateEngine {{
    pub fn new() -> Self {{
        Self {{
            state: AppState::default(),
        }}
    }}

    pub fn get_state(&self) -> AppState {{
        self.state.clone()
    }}

    pub fn increment(&mut self) -> AppState {{
        self.state.counter += 1;
        self.state.clone()
    }}

    pub fn decrement(&mut self) -> Result<AppState, CoreError> {{
        if self.state.counter <= 0 {{
            return Err(CoreError::NegativeValue);
        }}
        self.state.counter -= 1;
        Ok(self.state.clone())
    }}

    pub fn update_title(&mut self, new_title: &str) -> Result<AppState, CoreError> {{
        let trimmed = new_title.trim();
        if trimmed.is_empty() {{
            return Err(CoreError::EmptyTitle);
        }}
        self.state.title = trimmed.to_string();
        Ok(self.state.clone())
    }}
}}

impl Default for StateEngine {{
    fn default() -> Self {{
        Self::new()
    }}
}}
{sqlite_code}
pub fn greet(name: &str) -> String {{
    format!("Olá, {{}}! Rodando diretamente do núcleo em Rust.", name.trim())
}}

#[cfg(test)]
mod tests {{
    use super::*;

    #[test]
    fn test_greet() {{
        assert_eq!(
            greet("Desenvolvedor"),
            "Olá, Desenvolvedor! Rodando diretamente do núcleo em Rust."
        );
    }}

    #[test]
    fn test_increment_and_decrement() {{
        let mut engine = StateEngine::new();
        assert_eq!(engine.get_state().counter, 0);

        let s1 = engine.increment();
        assert_eq!(s1.counter, 1);

        let s2 = engine.decrement().expect("decrement deve funcionar acima de zero");
        assert_eq!(s2.counter, 0);

        let err = engine.decrement().unwrap_err();
        assert_eq!(err, CoreError::NegativeValue);
    }}

    #[test]
    fn test_update_title() {{
        let mut engine = StateEngine::new();
        assert!(engine.update_title("").is_err());
        assert!(engine.update_title("   ").is_err());
        let s = engine.update_title("Novo App").expect("título válido");
        assert_eq!(s.title, "Novo App");
    }}
{sqlite_test}
}}
"#,
        storage_error_variant = storage_error_variant,
        sqlite_code = sqlite_code,
        sqlite_test = sqlite_test
    )
}
