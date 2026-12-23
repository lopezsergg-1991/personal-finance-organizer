use finance_core::{Store, demo_scenarios};
use rusqlite::{Connection, params};
use std::collections::HashSet;
use tempfile::tempdir;

// Test-only independent fixture oracle; no reporting implementation yet.
// An annual expense occurs only in its anniversary month; one-time once.
fn reference_totals(path: &std::path::Path, month: &str) -> (i64, i64) {
    let conn = Connection::open(path).unwrap();
    conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN kind='income' THEN expected_cents ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN kind='expense' THEN expected_cents ELSE 0 END), 0)
         FROM financial_item_versions
         WHERE effective_month <= ?1 AND anchor_month <= ?1
          AND (recurrence='monthly'
               OR (recurrence='annual' AND substr(anchor_month,6,2)=substr(?1,6,2))
               OR (recurrence='one_time' AND anchor_month=?1))",
        params![month],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}
#[test]
fn reproducible_fixture_files_have_known_expected_totals_and_exact_records() {
    let dir = tempdir().unwrap();
    let scenarios = demo_scenarios().unwrap();
    assert_eq!(scenarios, demo_scenarios().unwrap());
    assert_eq!(scenarios.len(), 5);
    let mut household_ids = HashSet::new();
    let mut scenario_ids = HashSet::new();
    for scenario in scenarios {
        assert!(household_ids.insert(scenario.setup.id));
        assert!(scenario_ids.insert(scenario.id.clone()));
        let path = dir.path().join(format!("{}.sqlite", scenario.id));
        {
            let mut db = Store::open(&path).unwrap();
            db.create_setup(&scenario.setup).unwrap();
        }
        assert_eq!(
            Store::open(&path).unwrap().load_setup().unwrap(),
            Some(scenario.setup)
        );
        assert_eq!(
            reference_totals(&path, &scenario.reference_month),
            (
                scenario.expected_income_cents,
                scenario.expected_expense_cents
            ),
            "{}",
            scenario.id
        );
        if scenario.id == "irregular" {
            assert_eq!(reference_totals(&path, "2027-07"), (420000, 245000));
            assert_eq!(reference_totals(&path, "2028-06"), (420000, 365000));
        }
    }
}
#[test]
fn seeding_demo_databases_does_not_modify_separate_household_database() {
    let dir = tempdir().unwrap();
    let real_path = dir.path().join("real-test.sqlite");
    let scenarios = demo_scenarios().unwrap();
    let original = scenarios[0].setup.clone();
    {
        let mut real = Store::open(&real_path).unwrap();
        real.create_setup(&original).unwrap();
    }
    let before = std::fs::read(&real_path).unwrap();
    for scenario in scenarios {
        let path = dir.path().join(format!("demo-{}.sqlite", scenario.id));
        let mut demo = Store::open(&path).unwrap();
        demo.create_setup(&scenario.setup).unwrap();
    }
    assert_eq!(std::fs::read(&real_path).unwrap(), before);
    assert_eq!(
        Store::open(&real_path).unwrap().load_setup().unwrap(),
        Some(original)
    );
}
