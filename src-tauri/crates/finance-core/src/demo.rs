use crate::{HouseholdSetup, StoreError};
use serde::Deserialize;

const DATA: &str = include_str!("../fixtures/demo-households.json");

/// Fictional configuration for one isolated demo database. These are expected
/// amounts, not historical actuals. The reference-month totals are independent
/// test oracles for future reporting.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DemoScenario {
    pub id: String,
    pub title: String,
    pub description: String,
    pub reference_month: String,
    pub expected_income_cents: i64,
    pub expected_expense_cents: i64,
    pub setup: HouseholdSetup,
}

pub fn demo_scenarios() -> Result<Vec<DemoScenario>, StoreError> {
    Ok(serde_json::from_str(DATA)?)
}
