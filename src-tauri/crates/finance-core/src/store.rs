use crate::MAX_SAFE_CENTS;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params, types::Type};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt, path::Path, time::Duration};
use uuid::Uuid;

pub const SCHEMA_VERSION: i64 = 1;
// SQLite application_id identifies our files; not a credential or encryption key.
const APPLICATION_ID: i64 = 0x5046_4F31;
const MIGRATION_1: &str = include_str!("../migrations/001_household_setup.sql");

#[derive(Debug)]
pub enum StoreError {
    Sqlite(rusqlite::Error),
    InvalidInput(&'static str),
    UnsupportedSchema(i64),
    ForeignDatabase,
    Fixture(serde_json::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "SQLite operation failed: {error}"),
            Self::InvalidInput(message) => f.write_str(message),
            Self::UnsupportedSchema(version) => {
                write!(f, "Unsupported database schema version {version}.")
            }
            Self::ForeignDatabase => {
                f.write_str("This file is not a Personal Finance Organizer database.")
            }
            Self::Fixture(error) => write!(f, "Invalid synthetic dataset: {error}"),
        }
    }
}
impl std::error::Error for StoreError {}
impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sqlite(value)
    }
}
impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Fixture(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Income,
    Expense,
}
impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
        }
    }
    fn from_sql(row: &Row<'_>, index: usize) -> rusqlite::Result<Self> {
        match row.get::<_, String>(index)?.as_str() {
            "income" => Ok(Self::Income),
            "expense" => Ok(Self::Expense),
            _ => Err(bad_value(index, "invalid financial item kind")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recurrence {
    Monthly,
    Annual,
    OneTime,
}
impl Recurrence {
    fn as_str(self) -> &'static str {
        match self {
            Self::Monthly => "monthly",
            Self::Annual => "annual",
            Self::OneTime => "one_time",
        }
    }
    fn from_sql(row: &Row<'_>, index: usize) -> rusqlite::Result<Self> {
        match row.get::<_, String>(index)?.as_str() {
            "monthly" => Ok(Self::Monthly),
            "annual" => Ok(Self::Annual),
            "one_time" => Ok(Self::OneTime),
            _ => Err(bad_value(index, "invalid recurrence")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: Uuid,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub kind: Kind,
}
/// Initial expected configuration; this is not a user-confirmed actual.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancialItem {
    pub id: Uuid,
    pub version_id: Uuid,
    pub name: String,
    pub kind: Kind,
    pub category_id: Uuid,
    pub owner_member_id: Option<Uuid>,
    pub expected_cents: i64,
    pub recurrence: Recurrence,
    pub effective_month: String,
    pub anchor_month: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseholdSetup {
    pub id: Uuid,
    pub name: String,
    pub members: Vec<Member>,
    pub categories: Vec<Category>,
    pub items: Vec<FinancialItem>,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Open only an explicitly selected file. Application-path resolution and
    /// choosing between the actual and demo databases belong to the native host.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        migrate(&mut conn, MIGRATION_1)?;
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    /// Create one initial setup, atomically. A second setup cannot replace an
    /// existing household. The legacy migration/import marker will be added separately.
    pub fn create_setup(&mut self, setup: &HouseholdSetup) -> Result<(), StoreError> {
        validate_setup(setup)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let household = setup.id.to_string();
        tx.execute(
            "INSERT INTO households (id, name) VALUES (?1, ?2)",
            params![household, setup.name],
        )?;
        for member in &setup.members {
            tx.execute(
                "INSERT INTO members (id, household_id, name) VALUES (?1, ?2, ?3)",
                params![member.id.to_string(), household, member.name],
            )?;
        }
        for category in &setup.categories {
            tx.execute(
                "INSERT INTO categories (id, household_id, name, kind) VALUES (?1, ?2, ?3, ?4)",
                params![
                    category.id.to_string(),
                    household,
                    category.name,
                    category.kind.as_str()
                ],
            )?;
        }
        for item in &setup.items {
            let item_id = item.id.to_string();
            tx.execute(
                "INSERT INTO financial_items (id, household_id, kind) VALUES (?1, ?2, ?3)",
                params![item_id, household, item.kind.as_str()],
            )?;
            tx.execute(
                "INSERT INTO financial_item_versions
                    (id, household_id, item_id, kind, name, category_id, owner_member_id,
                    expected_cents, recurrence, effective_month, anchor_month)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    item.version_id.to_string(),
                    household,
                    item_id,
                    item.kind.as_str(),
                    item.name,
                    item.category_id.to_string(),
                    item.owner_member_id.map(|id| id.to_string()),
                    item.expected_cents,
                    item.recurrence.as_str(),
                    item.effective_month,
                    item.anchor_month
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Return the initially recorded setup. No date-based reporting or actuals
    /// are implemented here; later version editing will use a separate query.
    pub fn load_setup(&self) -> Result<Option<HouseholdSetup>, StoreError> {
        let Some((id, name)) = self
            .conn
            .query_row("SELECT id, name FROM households", [], |row| {
                Ok((read_uuid(row, 0)?, row.get::<_, String>(1)?))
            })
            .optional()?
        else {
            return Ok(None);
        };
        let household = id.to_string();
        let members = self
            .conn
            .prepare("SELECT id, name FROM members WHERE household_id=?1 ORDER BY rowid")?
            .query_map([&household], |row| {
                Ok(Member {
                    id: read_uuid(row, 0)?,
                    name: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let categories = self
            .conn
            .prepare("SELECT id, name, kind FROM categories WHERE household_id=?1 ORDER BY rowid")?
            .query_map([&household], |row| {
                Ok(Category {
                    id: read_uuid(row, 0)?,
                    name: row.get(1)?,
                    kind: Kind::from_sql(row, 2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let items = self
            .conn
            .prepare(
                "SELECT item_id, id, name, kind, category_id, owner_member_id, expected_cents,
                    recurrence, effective_month, anchor_month
             FROM financial_item_versions WHERE household_id=?1 ORDER BY rowid",
            )?
            .query_map([&household], |row| {
                Ok(FinancialItem {
                    id: read_uuid(row, 0)?,
                    version_id: read_uuid(row, 1)?,
                    name: row.get(2)?,
                    kind: Kind::from_sql(row, 3)?,
                    category_id: read_uuid(row, 4)?,
                    owner_member_id: row
                        .get::<_, Option<String>>(5)?
                        .map(|s| parse_uuid(&s, 5))
                        .transpose()?,
                    expected_cents: row.get(6)?,
                    recurrence: Recurrence::from_sql(row, 7)?,
                    effective_month: row.get(8)?,
                    anchor_month: row.get(9)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(HouseholdSetup {
            id,
            name,
            members,
            categories,
            items,
        }))
    }
}

fn migrate(conn: &mut Connection, initial_sql: &str) -> Result<(), StoreError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let application: i64 = tx.pragma_query_value(None, "application_id", |row| row.get(0))?;
    if version == SCHEMA_VERSION && application == APPLICATION_ID {
        tx.commit()?;
        return Ok(());
    }
    if version != 0 {
        return Err(if application == APPLICATION_ID {
            StoreError::UnsupportedSchema(version)
        } else {
            StoreError::ForeignDatabase
        });
    }
    let objects: i64 = tx.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
        [],
        |row| row.get(0),
    )?;
    if application != 0 || objects != 0 {
        return Err(StoreError::ForeignDatabase);
    }
    tx.execute_batch(initial_sql)?;
    tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}

fn bad_value(index: usize, message: &'static str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        index,
        Type::Text,
        std::io::Error::new(std::io::ErrorKind::InvalidData, message).into(),
    )
}
fn parse_uuid(value: &str, index: usize) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}
fn read_uuid(row: &Row<'_>, index: usize) -> rusqlite::Result<Uuid> {
    parse_uuid(&row.get::<_, String>(index)?, index)
}
fn name_valid(name: &str) -> bool {
    !name.is_empty() && name.trim() == name
}
fn valid_month(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[5..].iter().all(u8::is_ascii_digit)
        && &b[..4] != b"0000"
        && (&b[5..] >= b"01" && &b[5..] <= b"12")
}
fn validate_setup(setup: &HouseholdSetup) -> Result<(), StoreError> {
    let mut member_names = HashSet::new();
    if setup.id.is_nil() || !name_valid(&setup.name) {
        return Err(StoreError::InvalidInput(
            "Household identity and name are required.",
        ));
    }
    for member in &setup.members {
        if member.id.is_nil()
            || !name_valid(&member.name)
            || member.name.eq_ignore_ascii_case("Household")
            || !member_names.insert(member.name.to_lowercase())
        {
            return Err(StoreError::InvalidInput(
                "Members require unique, nonblank names and valid identities.",
            ));
        }
    }
    for category in &setup.categories {
        if category.id.is_nil() || !name_valid(&category.name) {
            return Err(StoreError::InvalidInput(
                "Categories require identities and nonblank names.",
            ));
        }
    }
    for item in &setup.items {
        if item.id.is_nil()
            || item.version_id.is_nil()
            || !name_valid(&item.name)
            || item.expected_cents <= 0
            || item.expected_cents > MAX_SAFE_CENTS
            || !valid_month(&item.effective_month)
            || !valid_month(&item.anchor_month)
        {
            return Err(StoreError::InvalidInput(
                "Financial items require valid dates, positive amounts, names and identities.",
            ));
        }
    }
    // IDs and ownership/category relationships are additionally verified by SQL constraints.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_rollback_keeps_version_and_schema_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rollback.sqlite");
        let mut conn = Connection::open(&path).unwrap();
        let bad = "CREATE TABLE partial (id INTEGER); CREATE TABLE broken (;";
        assert!(migrate(&mut conn, bad).is_err());
        drop(conn);
        let mut conn = Connection::open(&path).unwrap();
        let version: i64 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        let objects: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 0);
        assert_eq!(objects, 0);
        migrate(&mut conn, MIGRATION_1).unwrap();
        assert_eq!(
            conn.pragma_query_value::<i64, _>(None, "user_version", |row| row.get(0))
                .unwrap(),
            SCHEMA_VERSION
        );
    }
}
