use finance_core::{
    ImportDisposition, Kind, Recurrence, SCHEMA_VERSION, Store, StoreError, demo_scenarios,
};
use rusqlite::{Connection, OpenFlags, params};
use std::{fs, path::Path};
use tempfile::tempdir;
use uuid::Uuid;

const LEGACY: &str = r#"{
  "name": "García household",
  "members": ["Ana", "Luis"],
  "incomes": [
    {"name":"Salary A","amount":6000.25,"ownerType":"Member","ownerName":"Ana"},
    {"name":"Salary B","amount":4000.75,"ownerType":"Member","ownerName":"Luis"}
  ],
  "expenses": [
    {"name":"Mortgage","amount":2500,"ownerType":"Household","ownerName":"Household"},
    {"name":"Transit","amount":80.1,"ownerType":"Member","ownerName":"Luis"}
  ]
}
"#;
const MONTH: &str = "2027-01";

fn assert_empty(path: &Path) {
    let db = Connection::open(path).unwrap();
    for table in [
        "households",
        "members",
        "categories",
        "financial_items",
        "financial_item_versions",
        "legacy_import",
    ] {
        let count: i64 = db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
}

#[test]
fn imports_exact_amounts_and_ownership_backs_up_original_and_is_idempotent_after_reopen() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let backups = dir.path().join("backups");
    let mut db = Store::open(&path).unwrap();
    let result = db.import_legacy(LEGACY, MONTH, &backups).unwrap();
    assert_eq!(result.disposition, ImportDisposition::Imported);
    let saved = db.load_setup().unwrap().unwrap();
    assert_eq!(saved.id, result.household_id);
    assert_eq!(saved.name, "García household");
    assert_eq!(
        saved
            .members
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["Ana", "Luis"]
    );
    assert_eq!(saved.categories.len(), 2);
    assert!(saved.categories.iter().all(|c| c.name == "Uncategorized"));
    assert_eq!(saved.items.len(), 4);
    for (item, (name, cents, kind, owner)) in saved.items.iter().zip([
        ("Salary A", 600025, Kind::Income, Some(saved.members[0].id)),
        ("Salary B", 400075, Kind::Income, Some(saved.members[1].id)),
        ("Mortgage", 250000, Kind::Expense, None),
        ("Transit", 8010, Kind::Expense, Some(saved.members[1].id)),
    ]) {
        assert_eq!(
            (
                item.name.as_str(),
                item.expected_cents,
                item.kind,
                item.owner_member_id
            ),
            (name, cents, kind, owner)
        );
        assert_eq!(item.recurrence, Recurrence::Monthly);
        assert_eq!(item.effective_month, MONTH);
        assert_eq!(item.anchor_month, MONTH);
        assert!(
            saved
                .categories
                .iter()
                .any(|c| c.id == item.category_id && c.kind == item.kind)
        );
        assert!(!item.id.is_nil() && !item.version_id.is_nil());
    }
    let file = backups.join(&result.backup_filename);
    assert_eq!(fs::read(&file).unwrap(), LEGACY.as_bytes());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o077, 0);
        assert_eq!(
            fs::metadata(&backups).unwrap().permissions().mode() & 0o077,
            0
        );
    }
    drop(db);
    let mut db = Store::open(&path).unwrap();
    let retry = db.import_legacy(LEGACY, MONTH, &backups).unwrap();
    assert_eq!(retry.disposition, ImportDisposition::AlreadyImported);
    assert_eq!(retry.household_id, result.household_id);
    assert_eq!(retry.backup_filename, result.backup_filename);
    for (raw, month) in [
        (LEGACY.to_owned(), "2027-02"),
        (LEGACY.replace("6000.25", "6001.25"), MONTH),
        (format!("{LEGACY} "), MONTH),
    ] {
        assert!(matches!(
            db.import_legacy(&raw, month, &backups),
            Err(StoreError::ImportConflict(_))
        ));
    }
    assert_eq!(db.load_setup().unwrap(), Some(saved));
    assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
    let raw = Connection::open(&path).unwrap();
    let marker: (String, String, String) = raw
        .query_row(
            "SELECT household_id, source_sha256, effective_month FROM legacy_import",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(marker.0, result.household_id.to_string());
    assert_eq!(
        result.backup_filename,
        format!("legacy-household-{}.json", marker.1)
    );
    assert_eq!(marker.2, MONTH);
}

#[test]
fn accepts_older_household_without_expenses_and_no_invented_entries() {
    let dir = tempdir().unwrap();
    let mut db = Store::open(&dir.path().join("household.sqlite")).unwrap();
    db.import_legacy(
        r#"{"name":"Older household","members":[],"incomes":[]}"#,
        MONTH,
        &dir.path().join("backups"),
    )
    .unwrap();
    let saved = db.load_setup().unwrap().unwrap();
    assert_eq!(saved.name, "Older household");
    assert!(saved.members.is_empty() && saved.categories.is_empty() && saved.items.is_empty());
}

#[test]
fn rejects_invalid_legacy_sources_without_partial_data_or_backup() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let backups = dir.path().join("backups");
    let mut db = Store::open(&path).unwrap();
    let mut invalid = vec![
        "{".to_owned(),
        LEGACY.replace("\"Ana\", \"Luis\"", "\"Ana\", \"ANA\""),
        LEGACY.replace("\"Ana\", \"Luis\"", "\"Ana\", \"Household\""),
        LEGACY.replace("\"ownerName\":\"Ana\"", "\"ownerName\":\"Unknown\""),
        LEGACY.replace("\"ownerName\":\"Household\"", "\"ownerName\":\"Ana\""),
        LEGACY.replace("\"ownerType\":\"Member\"", "\"ownerType\":\"Other\""),
        LEGACY.replace("\"name\": \"García household\"", "\"name\": \" \""),
        LEGACY.replace(
            "\"name\": \"García household\"",
            "\"name\": \"García household\",\"extra\":true",
        ),
    ];
    for amount in [
        "1.001",
        "0.10000000000000001",
        "1e2",
        "\"1.00\"",
        "null",
        "-1",
        "0",
        "90071992547409.92",
    ] {
        invalid.push(LEGACY.replace("6000.25", amount));
    }
    for raw in invalid {
        assert!(
            matches!(
                db.import_legacy(&raw, MONTH, &backups),
                Err(StoreError::InvalidInput(_))
            ),
            "{raw}"
        );
    }
    assert!(matches!(
        db.import_legacy(LEGACY, "2027-13", &backups),
        Err(StoreError::InvalidInput(_))
    ));
    assert_empty(&path);
    assert!(!backups.exists());
}

#[test]
fn refuses_to_replace_existing_nonlegacy_household() {
    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    let mut db = Store::open(&dir.path().join("household.sqlite")).unwrap();
    let setup = demo_scenarios().unwrap().remove(0).setup;
    db.create_setup(&setup).unwrap();
    assert!(matches!(
        db.import_legacy(LEGACY, MONTH, &backups),
        Err(StoreError::ImportConflict(_))
    ));
    assert_eq!(db.load_setup().unwrap(), Some(setup));
    assert!(!backups.exists());
}

#[test]
fn backup_failure_prevents_all_database_writes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let backups = dir.path().join("backups");
    fs::write(&backups, b"keep me").unwrap();
    let mut db = Store::open(&path).unwrap();
    assert!(db.import_legacy(LEGACY, MONTH, &backups).is_err());
    assert_empty(&path);
    assert_eq!(fs::read(&backups).unwrap(), b"keep me");
}

#[test]
fn late_import_failure_rolls_back_every_row_retains_backup_and_retry_uses_same_source() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let backups = dir.path().join("backups");
    let mut db = Store::open(&path).unwrap();
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("CREATE TRIGGER fail_import BEFORE INSERT ON legacy_import BEGIN SELECT RAISE(ABORT, 'injected failure'); END;").unwrap();
    assert!(matches!(
        db.import_legacy(LEGACY, MONTH, &backups),
        Err(StoreError::Sqlite(_))
    ));
    assert_empty(&path);
    let backup = fs::read_dir(&backups)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(fs::read(&backup).unwrap(), LEGACY.as_bytes());
    raw.execute_batch("DROP TRIGGER fail_import;").unwrap();
    fs::write(&backup, b"corrupted backup").unwrap();
    assert!(matches!(
        db.import_legacy(LEGACY, MONTH, &backups),
        Err(StoreError::Backup(_))
    ));
    assert_eq!(fs::read(&backup).unwrap(), b"corrupted backup");
    assert_empty(&path);
    // Explicitly restore the original backup contents, then retry.
    fs::write(&backup, LEGACY.as_bytes()).unwrap();
    let result = db.import_legacy(LEGACY, MONTH, &backups).unwrap();
    assert_eq!(result.disposition, ImportDisposition::Imported);
    assert_eq!(db.load_setup().unwrap().unwrap().items.len(), 4);
    assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
}

#[test]
fn verification_failure_rolls_back_even_if_sql_insert_succeeds() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let mut db = Store::open(&path).unwrap();
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("CREATE TRIGGER alter_amount AFTER INSERT ON financial_item_versions BEGIN UPDATE financial_item_versions SET expected_cents=NEW.expected_cents+1 WHERE id=NEW.id; END;").unwrap();
    assert!(matches!(
        db.import_legacy(LEGACY, MONTH, &dir.path().join("backups")),
        Err(StoreError::VerificationFailed)
    ));
    assert_empty(&path);
}

// Build a real v1 database with committed data still in a WAL. A raw file copy
// would omit that data; the online backup must preserve it.
fn v1_fixture(path: &Path) -> (Connection, Uuid, Uuid) {
    let raw = Connection::open(path).unwrap();
    raw.pragma_update(None, "journal_mode", "WAL").unwrap();
    raw.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    raw.execute_batch(include_str!("../migrations/001_household_setup.sql"))
        .unwrap();
    raw.pragma_update(None, "application_id", 0x5046_4F31)
        .unwrap();
    raw.pragma_update(None, "user_version", 1).unwrap();
    let household = Uuid::new_v4();
    let member = Uuid::new_v4();
    raw.execute(
        "INSERT INTO households(id,name) VALUES(?1,'Preserved')",
        [household.to_string()],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO members(id,household_id,name) VALUES(?1,?2,'Existing member')",
        params![member.to_string(), household.to_string()],
    )
    .unwrap();
    let category = Uuid::new_v4();
    let item = Uuid::new_v4();
    let version = Uuid::new_v4();
    raw.execute(
        "INSERT INTO categories(id,household_id,name,kind) VALUES(?1,?2,'Pay','income')",
        params![category.to_string(), household.to_string()],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO financial_items(id,household_id,kind) VALUES(?1,?2,'income')",
        params![item.to_string(), household.to_string()],
    )
    .unwrap();
    raw.execute("INSERT INTO financial_item_versions(id,household_id,item_id,kind,name,category_id,owner_member_id,expected_cents,recurrence,effective_month,anchor_month) VALUES(?1,?2,?3,'income','Salary',?4,?5,123456,'monthly','2026-11','2026-11')", params![version.to_string(),household.to_string(),item.to_string(),category.to_string(),member.to_string()]).unwrap();
    (raw, household, member)
}

#[test]
fn upgrades_v1_with_wal_data_and_preserves_restorable_v1_backup() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let (source, household, member) = v1_fixture(&path);
    assert!(dir.path().join("household.sqlite-wal").exists());
    let db = Store::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let setup = db.load_setup().unwrap().unwrap();
    assert_eq!(setup.id, household);
    assert_eq!(setup.members[0].id, member);
    assert_eq!(setup.items[0].expected_cents, 123456);
    assert_eq!(setup.items[0].owner_member_id, Some(member));
    drop(db);
    drop(source);
    let backups = dir.path().join("backups");
    let backup = fs::read_dir(&backups)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let saved = Connection::open_with_flags(&backup, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let version: i64 = saved
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
    let integrity: String = saved
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let cents: i64 = saved
        .query_row(
            "SELECT expected_cents FROM financial_item_versions",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cents, 123456);
    let count: i64 = saved
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='legacy_import'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    drop(saved);
    assert_eq!(
        Store::open(&path).unwrap().load_setup().unwrap(),
        Some(setup.clone())
    );
    // Read-only reopening of a WAL-mode snapshot can create SQLite sidecars;
    // count actual snapshots, not journal housekeeping files.
    assert_eq!(
        fs::read_dir(&backups)
            .unwrap()
            .filter(|e| e
                .as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|s| s == "sqlite"))
            .count(),
        1
    );
    let restore_dir = tempdir().unwrap();
    let restored = restore_dir.path().join("restored.sqlite");
    fs::copy(&backup, &restored).unwrap();
    assert_eq!(
        Store::open(&restored).unwrap().load_setup().unwrap(),
        Some(setup)
    );
}

#[test]
fn v1_upgrade_aborts_when_backup_cannot_be_created() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let (source, household, _) = v1_fixture(&path);
    fs::write(dir.path().join("backups"), "blocked").unwrap();
    assert!(Store::open(&path).is_err());
    let version: i64 = source
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
    let id: String = source
        .query_row("SELECT id FROM households", [], |r| r.get(0))
        .unwrap();
    assert_eq!(id, household.to_string());
    let cents: i64 = source
        .query_row(
            "SELECT expected_cents FROM financial_item_versions",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cents, 123456);
    let count: i64 = source
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name='legacy_import'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
