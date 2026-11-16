use serde::{Deserialize, Serialize};
use thiserror::Error;

const VERSION_ONE: &str = "20261116000000000001";
const VERSION_TWO: &str = "20261116000000000002";
const SQL_ONE: &str = include_str!("../sql/20261116000000000001.sql");
const SQL_TWO: &str = include_str!("../sql/20261116000000000002.sql");

const MIGRATIONS: &[dbm_sqlite::Migration<'static>] = &[
    dbm_sqlite::Migration {
        version: VERSION_ONE,
        sql: SQL_ONE,
    },
    dbm_sqlite::Migration {
        version: VERSION_TWO,
        sql: SQL_TWO,
    },
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LedgerError {
    #[error("O favorecido não pode ser vazio")]
    EmptyPayee,
    #[error("O valor tem de ser maior que zero")]
    AmountNotPositive,
    #[error("O dia tem de estar em AAAA-MM-DD")]
    BadDate,
    #[error("A categoria não pode ser vazia")]
    EmptyCategory,
    #[error("Erro de persistência: {0}")]
    Storage(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Expense {
    pub id: i64,
    pub payee: String,
    pub amount_cents: i64,
    pub spent_on: String,
    pub category: String,
}

pub struct Ledger {
    database: Option<dbm_sqlite::Database>,
    scratch: Option<std::path::PathBuf>,
}

impl Ledger {
    pub fn in_memory() -> Result<Self, LedgerError> {
        let directory = scratch_directory();
        std::fs::create_dir_all(&directory).map_err(|err| LedgerError::Storage(err.to_string()))?;
        let path = directory.join("ledger.sqlite");
        let Some(path) = path.to_str() else {
            let _ = std::fs::remove_dir_all(&directory);
            return Err(LedgerError::Storage(
                "caminho do arquivo temporário não é unicode".to_string(),
            ));
        };
        match Self::open(path) {
            Ok(mut ledger) => {
                ledger.scratch = Some(directory);
                Ok(ledger)
            }
            Err(err) => {
                let _ = std::fs::remove_dir_all(&directory);
                Err(err)
            }
        }
    }

    pub fn open(path: &str) -> Result<Self, LedgerError> {
        let path = resolved_database_path(path).map_err(LedgerError::Storage)?;
        let database = dbm_sqlite::Database::open(&path, MIGRATIONS)
            .map_err(|err| LedgerError::Storage(err.to_string()))?;
        Ok(Self {
            database: Some(database),
            scratch: None,
        })
    }

    pub fn add(
        &self,
        payee: &str,
        amount_cents: i64,
        spent_on: &str,
        category: &str,
    ) -> Result<Expense, LedgerError> {
        let payee = required_text(payee, LedgerError::EmptyPayee)?;
        let category = required_text(category, LedgerError::EmptyCategory)?;
        if amount_cents <= 0 {
            return Err(LedgerError::AmountNotPositive);
        }
        if !valid_date(spent_on) {
            return Err(LedgerError::BadDate);
        }
        let connection = self.connection()?;
        connection
            .execute(
                "INSERT INTO expense (payee, amount_cents, spent_on, category)
                 VALUES (?1, CAST(?2 AS INTEGER), ?3, ?4)",
                [
                    payee.as_str(),
                    amount_cents.to_string().as_str(),
                    spent_on,
                    category.as_str(),
                ],
            )
            .map_err(|err| LedgerError::Storage(err.to_string()))?;
        let id = connection.last_insert_rowid();
        Ok(Expense {
            id,
            payee,
            amount_cents,
            spent_on: spent_on.to_string(),
            category,
        })
    }

    pub fn list(&self) -> Result<Vec<Expense>, LedgerError> {
        let connection = self.connection()?;
        let mut statement = connection
            .prepare(
                "SELECT id, payee, amount_cents, spent_on, category
                 FROM expense
                 ORDER BY id DESC",
            )
            .map_err(|err| LedgerError::Storage(err.to_string()))?;
        let rows = statement
            .query_map([], |row| {
                Ok(Expense {
                    id: row.get(0)?,
                    payee: row.get(1)?,
                    amount_cents: row.get(2)?,
                    spent_on: row.get(3)?,
                    category: row.get(4)?,
                })
            })
            .map_err(|err| LedgerError::Storage(err.to_string()))?;
        let mut expenses = Vec::new();
        for row in rows {
            expenses.push(row.map_err(|err| LedgerError::Storage(err.to_string()))?);
        }
        Ok(expenses)
    }

    fn connection(&self) -> Result<dbm_sqlite::ConnectionGuard<'_>, LedgerError> {
        let database = self
            .database
            .as_ref()
            .ok_or_else(|| LedgerError::Storage("a conexão já foi encerrada".to_string()))?;
        database
            .connection()
            .map_err(|err| LedgerError::Storage(err.to_string()))
    }
}

impl Drop for Ledger {
    fn drop(&mut self) {
        self.database.take();
        if let Some(directory) = self.scratch.take() {
            let _ = std::fs::remove_dir_all(directory);
        }
    }
}

pub fn parse_amount_reais(text: &str) -> Result<i64, LedgerError> {
    let trimmed = text.trim();
    if trimmed.is_empty() || (trimmed.contains(',') && trimmed.contains('.')) {
        return Err(LedgerError::AmountNotPositive);
    }
    let normalized = if trimmed.contains(',') {
        trimmed.replace(',', ".")
    } else {
        trimmed.to_string()
    };
    let mut parts = normalized.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    if parts.next().is_some()
        || whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
    {
        return Err(LedgerError::AmountNotPositive);
    }
    let fraction = match fraction {
        None => "00".to_string(),
        Some(value)
            if value.is_empty()
                || value.len() > 2
                || !value.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            return Err(LedgerError::AmountNotPositive);
        }
        Some(value) if value.len() == 1 => format!("{value}0"),
        Some(value) => value.to_string(),
    };
    let cents: i64 = format!("{whole}{fraction}")
        .parse()
        .map_err(|_| LedgerError::AmountNotPositive)?;
    if cents <= 0 {
        return Err(LedgerError::AmountNotPositive);
    }
    Ok(cents)
}

fn required_text(value: &str, empty: LedgerError) -> Result<String, LedgerError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(empty);
    }
    Ok(trimmed.to_string())
}

fn valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 {
        return false;
    }
    for (index, byte) in bytes.iter().enumerate() {
        if index == 4 || index == 7 {
            if *byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_digit() {
            return false;
        }
    }
    true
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
        "jirau-ledger-{}-{}-{}",
        std::process::id(),
        n,
        nanos
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_an_expense_and_lists_the_newest_first() {
        let ledger = Ledger::in_memory().expect("open");
        ledger
            .add("Padaria", 1250, "2026-11-16", "alimentacao")
            .expect("padaria");
        ledger
            .add("Ônibus", 450, "2026-11-16", "transporte")
            .expect("onibus");
        let expenses = ledger.list().expect("list");
        assert_eq!(expenses.len(), 2);
        assert_eq!(expenses[0].payee, "Ônibus");
        assert_eq!(expenses[0].amount_cents, 450);
        assert_eq!(expenses[1].payee, "Padaria");
        assert_eq!(expenses[1].category, "alimentacao");
    }

    #[test]
    fn rejects_empty_payee_zero_amount_bad_date_and_empty_category() {
        let ledger = Ledger::in_memory().expect("open");
        assert_eq!(
            ledger
                .add("  ", 100, "2026-11-16", "geral")
                .expect_err("payee"),
            LedgerError::EmptyPayee
        );
        assert_eq!(
            ledger
                .add("Padaria", 0, "2026-11-16", "geral")
                .expect_err("amount"),
            LedgerError::AmountNotPositive
        );
        assert_eq!(
            ledger
                .add("Padaria", 100, "16/11/2026", "geral")
                .expect_err("date"),
            LedgerError::BadDate
        );
        assert_eq!(
            ledger
                .add("Padaria", 100, "2026-11-16", " ")
                .expect_err("category"),
            LedgerError::EmptyCategory
        );
        assert!(ledger.list().expect("list").is_empty());
    }

    #[test]
    fn parses_reais_into_cents() {
        assert_eq!(parse_amount_reais("12,50").expect("comma"), 1250);
        assert_eq!(parse_amount_reais("12.5").expect("one digit"), 1250);
        assert_eq!(parse_amount_reais("0,50").expect("half"), 50);
        assert_eq!(
            parse_amount_reais("0").expect_err("zero"),
            LedgerError::AmountNotPositive
        );
        assert_eq!(
            parse_amount_reais("12.345").expect_err("extra"),
            LedgerError::AmountNotPositive
        );
    }

    #[test]
    fn older_schema_keeps_the_row_when_category_arrives() {
        let directory = scratch_directory();
        std::fs::create_dir_all(&directory).expect("dir");
        let path = directory.join("ledger.sqlite");
        let path = path.to_str().expect("unicode");
        let first = [dbm_sqlite::Migration {
            version: VERSION_ONE,
            sql: SQL_ONE,
        }];
        {
            let database = dbm_sqlite::Database::open(path, &first).expect("v1");
            let connection = database.connection().expect("connection");
            connection
                .execute(
                    "INSERT INTO expense (payee, amount_cents, spent_on)
                     VALUES ('Padaria', CAST(?1 AS INTEGER), '2026-11-16')",
                    ["1250"],
                )
                .expect("insert");
        }
        let ledger = Ledger::open(path).expect("v2");
        let expenses = ledger.list().expect("list");
        assert_eq!(expenses.len(), 1);
        assert_eq!(expenses[0].payee, "Padaria");
        assert_eq!(expenses[0].amount_cents, 1250);
        assert_eq!(expenses[0].category, "geral");
        drop(ledger);
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn phone_sql_matches_the_published_chain() {
        let published = include_str!("../sql/ledger-head.txt");
        assert_eq!(
            checksum_line(published, VERSION_ONE).as_deref(),
            Some(checksum(SQL_ONE.as_bytes()).as_str())
        );
        assert_eq!(
            checksum_line(published, VERSION_TWO).as_deref(),
            Some(checksum(SQL_TWO.as_bytes()).as_str())
        );
    }

    fn checksum(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(bytes);
        let mut hex = String::new();
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        format!("sha256:raw:v1:{hex}")
    }

    fn checksum_line(published: &str, version: &str) -> Option<String> {
        for line in published.lines() {
            let mut parts = line.split(' ');
            if parts.next() == Some(version) {
                return parts.next().map(str::to_string);
            }
        }
        None
    }
}
