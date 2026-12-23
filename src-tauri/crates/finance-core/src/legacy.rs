//! Safely import the legacy localStorage household snapshot as expected amounts.
//! No actual financial records are invented, and the original source is not cleared.

use crate::{
    Category, FinancialItem, HouseholdSetup, Kind, Member, Recurrence, Store, StoreError,
    backup::legacy_source_backup,
    parse_usd_cents,
    store::{insert_setup, load_setup_from, valid_month, validate_setup},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportDisposition {
    Imported,
    AlreadyImported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyImportResult {
    pub disposition: ImportDisposition,
    pub household_id: Uuid,
    pub backup_filename: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyHousehold {
    name: String,
    members: Vec<String>,
    incomes: Vec<LegacyItem>,
    #[serde(default)]
    expenses: Vec<LegacyItem>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyItem {
    name: String,
    amount: Box<RawValue>,
    owner_type: OwnerType,
    owner_name: String,
}
#[derive(Deserialize)]
enum OwnerType {
    Household,
    Member,
}

fn prepare_setup(raw: &str, month: &str) -> Result<HouseholdSetup, StoreError> {
    if !valid_month(month) {
        return Err(StoreError::InvalidInput(
            "Select a valid effective month for the import.",
        ));
    }
    let source: LegacyHousehold = serde_json::from_str(raw).map_err(|_| {
        StoreError::InvalidInput("Legacy household data is malformed or contains unsupported fields. Correct the source before importing.")
    })?;
    let mut setup = HouseholdSetup {
        id: Uuid::new_v4(),
        name: source.name,
        members: source
            .members
            .into_iter()
            .map(|name| Member {
                id: Uuid::new_v4(),
                name,
            })
            .collect(),
        categories: Vec::new(),
        items: Vec::new(),
    };
    // Validate household/name/member rules before looking up ownership.
    validate_setup(&setup)?;
    for (kind, entries) in [
        (Kind::Income, source.incomes),
        (Kind::Expense, source.expenses),
    ] {
        if entries.is_empty() {
            continue;
        }
        let category_id = Uuid::new_v4();
        setup.categories.push(Category {
            id: category_id,
            name: "Uncategorized".into(),
            kind,
        });
        for item in entries {
            let owner = match item.owner_type {
                OwnerType::Household if item.owner_name == "Household" => None,
                OwnerType::Member => Some(
                    setup
                        .members
                        .iter()
                        .find(|m| m.name == item.owner_name)
                        .ok_or(StoreError::InvalidInput(
                            "An entry references an unknown household member.",
                        ))?
                        .id,
                ),
                _ => {
                    return Err(StoreError::InvalidInput(
                        "An entry has an invalid household owner.",
                    ));
                }
            };
            // RawValue preserves the original JSON numeric lexeme, unlike f64
            // or a reserialized floating-point number. Never round legacy data.
            let expected_cents = parse_usd_cents(item.amount.get())?;
            setup.items.push(FinancialItem {
                id: Uuid::new_v4(),
                version_id: Uuid::new_v4(),
                name: item.name,
                kind,
                category_id,
                owner_member_id: owner,
                expected_cents,
                recurrence: Recurrence::Monthly,
                effective_month: month.into(),
                anchor_month: month.into(),
            });
        }
    }
    validate_setup(&setup)?;
    Ok(setup)
}

fn existing_import(
    conn: &Connection,
    digest: &str,
    effective_month: &str,
) -> Result<Option<Uuid>, StoreError> {
    let marker: Option<(String, String, String)> = conn.query_row(
        "SELECT household_id, source_sha256, effective_month FROM legacy_import WHERE singleton=1",
        [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).optional()?;
    if let Some((household_id, source, month)) = marker {
        if source != digest || month != effective_month {
            return Err(StoreError::ImportConflict(
                "This database has already imported a different snapshot or effective month.",
            ));
        }
        let id = Uuid::parse_str(&household_id).map_err(|_| StoreError::VerificationFailed)?;
        let existing = load_setup_from(conn)?.ok_or(StoreError::VerificationFailed)?;
        if existing.id != id {
            return Err(StoreError::VerificationFailed);
        }
        return Ok(Some(id));
    }
    let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM households)", [], |row| {
        row.get(0)
    })?;
    if exists {
        return Err(StoreError::ImportConflict(
            "This database already contains a household; it will not be replaced.",
        ));
    }
    Ok(None)
}

impl Store {
    /// Import the exact raw JSON stored at the legacy household key, into a
    /// single empty destination. The native host must choose the real DB and
    /// trusted private backup directory; no webview-provided paths.
    /// Same bytes + same effective month return the existing ID without changes.
    pub fn import_legacy(
        &mut self,
        raw: &str,
        effective_month: &str,
        backup_dir: &Path,
    ) -> Result<LegacyImportResult, StoreError> {
        let setup = prepare_setup(raw, effective_month)?;
        let digest = format!("{:x}", Sha256::digest(raw.as_bytes()));
        // Refuse existing/conflicting data before creating any unnecessary backup.
        existing_import(&self.conn, &digest, effective_month)?;
        // This exact, private no-overwrite copy must succeed before DB writes.
        let backup_filename = legacy_source_backup(backup_dir, &digest, raw.as_bytes())?;
        // Check again under the write lock. This handles competing import attempts.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(id) = existing_import(&tx, &digest, effective_month)? {
            tx.commit()?;
            return Ok(LegacyImportResult {
                disposition: ImportDisposition::AlreadyImported,
                household_id: id,
                backup_filename,
            });
        }
        insert_setup(&tx, &setup)?;
        tx.execute(
            "INSERT INTO legacy_import (singleton, household_id, source_sha256, effective_month)
             VALUES (1, ?1, ?2, ?3)",
            params![setup.id.to_string(), digest, effective_month],
        )?;
        // Verify every persisted value and relationship before committing the marker.
        if load_setup_from(&tx)?.as_ref() != Some(&setup) {
            return Err(StoreError::VerificationFailed);
        }
        tx.commit()?;
        Ok(LegacyImportResult {
            disposition: ImportDisposition::Imported,
            household_id: setup.id,
            backup_filename,
        })
    }
}
