//! Native financial persistence, independent of the Tauri webview.
//! This increment never opens the application's real household database.

mod backup;
mod demo;
mod legacy;
mod money;
mod store;

pub use demo::{DemoScenario, demo_scenarios};
pub use legacy::{ImportDisposition, LegacyImportResult};
pub use money::{MAX_SAFE_CENTS, parse_usd_cents};
pub use store::{
    Category, FinancialItem, HouseholdSetup, Kind, Member, Recurrence, SCHEMA_VERSION, Store,
    StoreError,
};
