use finance_core::{Kind, MAX_SAFE_CENTS, SCHEMA_VERSION, Store, StoreError, demo_scenarios};
use rusqlite::{Connection, params};
use tempfile::tempdir;
use uuid::Uuid;

fn scenario(id: &str) -> finance_core::DemoScenario {
    demo_scenarios()
        .unwrap()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap()
}

#[test]
fn fresh_database_round_trips_and_reopens_with_exact_ids_and_cents() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("household.sqlite");
    let setup = scenario("dual-income").setup;
    {
        let mut db = Store::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
        assert!(db.load_setup().unwrap().is_none());
        db.create_setup(&setup).unwrap();
        assert_eq!(db.load_setup().unwrap(), Some(setup.clone()));
    }
    let mut reopened = Store::open(&path).unwrap();
    assert_eq!(reopened.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(reopened.load_setup().unwrap(), Some(setup.clone()));
    // A retry or different household cannot silently overwrite the first.
    assert!(reopened.create_setup(&setup).is_err());
    assert!(
        reopened
            .create_setup(&scenario("single-income").setup)
            .is_err()
    );
    assert_eq!(reopened.load_setup().unwrap(), Some(setup));
}

#[test]
fn foreign_key_failure_rolls_back_entire_setup_and_retry_succeeds() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("rollback.sqlite");
    let good = scenario("dual-income").setup;
    let mut bad = good.clone();
    bad.items.last_mut().unwrap().owner_member_id = Some(Uuid::new_v4());
    let mut db = Store::open(&path).unwrap();
    assert!(matches!(db.create_setup(&bad), Err(StoreError::Sqlite(_))));
    assert!(db.load_setup().unwrap().is_none());
    // The failed item was last: all previously inserted rows must be rolled back.
    let conn = Connection::open(&path).unwrap();
    for table in [
        "households",
        "members",
        "categories",
        "financial_items",
        "financial_item_versions",
    ] {
        let count: i64 = conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    drop(conn);
    db.create_setup(&good).unwrap();
    assert_eq!(db.load_setup().unwrap(), Some(good));
}

#[test]
fn category_kind_constraint_rejects_mismatched_income_or_expense() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("category.sqlite");
    let mut setup = scenario("single-income").setup;
    let expense = setup
        .categories
        .iter()
        .find(|c| c.kind == Kind::Expense)
        .unwrap()
        .id;
    setup
        .items
        .iter_mut()
        .find(|i| i.kind == Kind::Income)
        .unwrap()
        .category_id = expense;
    let mut db = Store::open(&path).unwrap();
    assert!(matches!(
        db.create_setup(&setup),
        Err(StoreError::Sqlite(_))
    ));
    assert!(db.load_setup().unwrap().is_none());
}

#[test]
fn setup_rejects_invalid_input_and_duplicate_member_names_without_writes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("invalid.sqlite");
    let good = scenario("dual-income").setup;
    let mut db = Store::open(&path).unwrap();
    for invalid_amount in [0, -1, MAX_SAFE_CENTS + 1] {
        let mut invalid = good.clone();
        invalid.items[0].expected_cents = invalid_amount;
        assert!(matches!(
            db.create_setup(&invalid),
            Err(StoreError::InvalidInput(_))
        ));
    }
    for invalid in [
        "2027-00",
        "2027-13",
        "0000-01",
        "2027-1",
        "27-01",
        "2027-０１",
    ] {
        let mut bad = good.clone();
        bad.items[0].effective_month = invalid.into();
        assert!(
            matches!(db.create_setup(&bad), Err(StoreError::InvalidInput(_))),
            "{invalid}"
        );
    }
    let mut bad = good.clone();
    bad.members[1].name = bad.members[0].name.to_uppercase();
    assert!(matches!(
        db.create_setup(&bad),
        Err(StoreError::InvalidInput(_))
    ));
    assert!(db.load_setup().unwrap().is_none());
    let mut max = good;
    max.items[0].expected_cents = MAX_SAFE_CENTS;
    db.create_setup(&max).unwrap();
    assert_eq!(
        db.load_setup().unwrap().unwrap().items[0].expected_cents,
        MAX_SAFE_CENTS
    );
}

#[test]
fn constraints_remain_enforced_even_outside_repository_validation() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("constraints.sqlite");
    let setup = scenario("single-income").setup;
    {
        let mut db = Store::open(&path).unwrap();
        db.create_setup(&setup).unwrap();
    }
    let conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    let version = setup.items[0].version_id.to_string();
    for amount in [0, -1, MAX_SAFE_CENTS + 1] {
        assert!(
            conn.execute(
                "UPDATE financial_item_versions SET expected_cents=?1 WHERE id=?2",
                params![amount, version]
            )
            .is_err()
        );
    }
    assert!(
        conn.execute(
            "UPDATE financial_item_versions SET effective_month='2027-13' WHERE id=?1",
            [&version]
        )
        .is_err()
    );
    assert!(
        conn.execute(
            "UPDATE financial_item_versions SET owner_member_id=?1 WHERE id=?2",
            params![Uuid::new_v4().to_string(), version]
        )
        .is_err()
    );
    assert!(
        conn.execute(
            "UPDATE financial_items SET kind='expense' WHERE id=?1",
            [setup.items[0].id.to_string()]
        )
        .is_err()
    );
    assert!(
        conn.execute(
            "DELETE FROM members WHERE id=?1",
            [setup.members[0].id.to_string()]
        )
        .is_err()
    );
    drop(conn);
    assert_eq!(
        Store::open(&path).unwrap().load_setup().unwrap(),
        Some(setup)
    );
}

#[test]
fn ownership_reference_survives_a_display_name_change() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("identity.sqlite");
    let mut setup = scenario("dual-income").setup;
    let member = setup.members[0].id;
    {
        let mut db = Store::open(&path).unwrap();
        db.create_setup(&setup).unwrap();
    }
    let conn = Connection::open(&path).unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    conn.execute(
        "UPDATE members SET name=?1 WHERE id=?2",
        params!["Renamed Alex", member.to_string()],
    )
    .unwrap();
    drop(conn);
    setup.members[0].name = "Renamed Alex".into();
    assert_eq!(
        Store::open(&path).unwrap().load_setup().unwrap(),
        Some(setup)
    );
}

#[test]
fn refuses_foreign_database_and_future_schema_without_overwriting() {
    let dir = tempdir().unwrap();
    let foreign = dir.path().join("foreign.sqlite");
    let raw = Connection::open(&foreign).unwrap();
    raw.execute_batch(
        "CREATE TABLE keep_me (value TEXT); INSERT INTO keep_me VALUES ('preserve');",
    )
    .unwrap();
    drop(raw);
    assert!(matches!(
        Store::open(&foreign),
        Err(StoreError::ForeignDatabase)
    ));
    let raw = Connection::open(&foreign).unwrap();
    let value: String = raw
        .query_row("SELECT value FROM keep_me", [], |r| r.get(0))
        .unwrap();
    assert_eq!(value, "preserve");
    let version: i64 = raw
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 0);

    let future = dir.path().join("future.sqlite");
    let mut db = Store::open(&future).unwrap();
    db.create_setup(&scenario("empty").setup).unwrap();
    drop(db);
    let raw = Connection::open(&future).unwrap();
    raw.pragma_update(None, "user_version", 99).unwrap();
    drop(raw);
    assert!(matches!(
        Store::open(&future),
        Err(StoreError::UnsupportedSchema(99))
    ));
    let raw = Connection::open(&future).unwrap();
    let version: i64 = raw
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    let count: i64 = raw
        .query_row("SELECT count(*) FROM households", [], |r| r.get(0))
        .unwrap();
    assert_eq!((version, count), (99, 1));
}

#[test]
fn opening_a_directory_as_database_returns_error() {
    let dir = tempdir().unwrap();
    assert!(Store::open(dir.path()).is_err());
}
