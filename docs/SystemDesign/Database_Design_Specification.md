# Database Design Specification — v1.1 / DEV-003

Status: approved product design; DEV-003.2 migrations 001–002 and native SQLite core implemented for household setup, validated legacy import and upgrade backups. Monthly history, actuals, application path resolution, live migration, interactive restore and UI are not yet implemented. The prior v1.0 master specification is retained for history. See ADR-006 and ADR-007.

## Scope and invariants

- One household per SQLite database; actual data and each demo scenario are separate databases.
- Stable UUIDs for household, members, categories, financial items, versions, reviews and monthly-value revisions. Never identify a persisted record by its display name or array index.
- Local per-user application data directory, no service or runtime network required. SQLite is not encrypted by default; no claim of encryption at rest.
- USD only in DEV-003. Store amount in integer cents (SQLite INTEGER / Rust i64), transport safe-range integer cents to TypeScript. Validate decimal input from its string representation; at most two fractional digits, reject invalid, negative, overflow, scientific notation and non-finite inputs. Amounts are nonnegative; income versus expense determines direction. Expected recurring amounts must be positive; confirmed zero is valid. Check aggregation overflow in the reporting layer.
- Financial item has exactly one owner: shared household or one member of that household. Shared items appear exactly once in household totals and are excluded from individual filters. Cross-household and orphan references are invalid.
- Every database connection enables foreign-key enforcement; use restrictive foreign keys, uniqueness and CHECK constraints, bound parameters and transactions. No cascading deletion of financial history.
- Store month as canonical YYYY-MM (validate real calendar month in domain and SQL constraints); creation/update audit times in UTC. Month boundaries are calendar months, not UTC timestamp cutoffs.

## Logical entities

| Entity | Required data and constraints |
| --- | --- |
| Household | UUID, name, currency USD, lifecycle, creation/update timestamps; enforce singleton identity in this database. |
| Member | UUID, household ID, display name, lifecycle, timestamps. Member IDs remain stable when names change. Archived members remain resolvable. |
| Category | UUID, household ID, display name, applicable income/expense classification, lifecycle, timestamps. Start with categories and Uncategorized; defer subcategories. |
| FinancialItem | UUID, household ID, income/expense kind (immutable), lifecycle, timestamps. The item is the stable identity; effective configuration lives in versions. |
| FinancialItemVersion | UUID, item ID, effective month, name, category ID, nullable member owner ID (NULL means explicitly household-owned), expected cents, recurrence and schedule anchor month, lifecycle snapshot. Unique (item ID, effective month). A version supersedes the previous version starting that month; future forecast stops when an inactive/archived version applies. |
| MonthlyReview | UUID, household ID, month, status Draft/Completed, timestamps; unique household+month. Draft state persists and can be resumed. |
| MonthlyValue | UUID, review ID, item ID, month, revision sequence, confirmed amount cents, version ID or historical owner/category/name snapshot, confirmation timestamp, correction reason when applicable. Unique item+month+revision; latest revision is used in current actual reporting. Enforce consistency of month, review, household, item and version/snapshot. Old revisions are never overwritten or removed. |
| SchemaMigration | Version/checksum or equivalent ordered migration ledger; migration and version advancement are atomic. Import marker identifies the legacy import once per destination database. |

Every item version and monthly value preserves historical attribution. If category/member names change, use retained snapshot labels for recorded history or a clear explicit display rule; at minimum the recorded category/owner IDs never change. Archived objects remain queryable for historical reporting. A member cannot become archived while active items still reference that member without first reassigning or archiving those items in the same or preceding transaction.

## Time and recurrence

- Monthly: applies from its anchor month onward when active.
- Annual: applies once each year in the anchor month; no monthly amortization is included in cash-flow totals.
- One-time: applies to exactly its selected calendar month and never repeats.
- Variable recurring items keep an expected value, with a previous confirmed value offered as a review suggestion, not automatically confirmed.
- Choose a version based on the latest effective month at or before the reporting month. No future configuration may retroactively modify a confirmed value. Historical actual edits use an explicit correction workflow; changes to expected historical configurations must not silently alter a confirmed report.
- Draft reviews can store draft inputs separately from confirmed revisions. Only explicit user confirmation creates actual values; completing a review verifies that the intended scope has been confirmed (or explicitly recorded as zero). Partial actuals are labeled incomplete, not treated as full-month actuals. Support creating an earlier review and entering its actuals without inventing other months.

## Reporting rules

For a selected month and scope, sum the latest applicable confirmed revision for actuals, or the applicable scheduled configuration for projections, never both for the same metric. Net cash flow = income minus expenses. No amount for a missing actual is equivalent to a confirmed zero; display coverage/incomplete state separately. Do not double-count shared entries or multiple revisions. Use the same aggregation for summary cards, charts, tables and drilldown. No balance/net-worth calculation without account data.

## Migration from localStorage

Read the legacy household JSON via the frontend adapter and validate all fields, owner references, names, amounts and absent legacy expenses. Preserve an exact user-local backup of the source before opening the import transaction. Map members/owners to durable IDs; do not silently guess ambiguous references, round invalid amounts, or invent categories (use Uncategorized). Ask for correction when malformed data cannot be mapped. Import as expected monthly configuration from an explicit migration/start month, not a confirmed historical value. In an atomic transaction insert normalized rows and a durable import marker; verify counts, values and ownership mapping before success. Retry is idempotent; on failure, rollback, retain original source and show actionable error. Read from SQLite after verified migration; no ongoing dual-writing. Do not clear legacy localStorage until a deliberate, separately validated cleanup.

## Recovery and isolation

Create consistent backups before migration/schema upgrade/replacement using SQLite-aware backup operations (live WAL files must not be copied naively). Validate backup integrity and schema compatibility before restore; stage in a temporary location, keep original until replacement is confirmed, and provide recovery errors. Serialize writes and surface I/O failures without showing success. Use separate real/demo/test database files; resetting demo data must be impossible against a real database. Tests use temporary directories, synthetic fixtures and deterministic dates/IDs; no actual account information in Git or logs. The existing development reset script must be removed or rewritten safely before SQLite becomes primary.

## Deferred

Accounts, budgets, subcategories, multi-currency, transaction-level accounting, multi-household databases, bank integration, cloud sync, encryption and investment tracking. Do not add speculative tables merely for future features.

## Schema implementation exit gate (DEV-003.2)

Deliver versioned SQL migrations, native repository tests with real SQLite, API DTO validation, persistent database reopen checks, rollback and duplicate import checks, backup/recovery smoke tests and frontend contract tests. Demonstrate native macOS build and migration with synthetic data; record decisions or schema changes in the master and ADRs. The initial schema may be delivered in incremental migrations; do not claim later historical/reporting functionality exists before DEV-003.3–6.

## Physical migration 001 (DEV-003.2 initial foundation)

`src-tauri/crates/finance-core/migrations/001_household_setup.sql` creates STRICT tables for households, members, categories, financial_items and financial_item_versions. The SQLite application_id identifies our database, user_version=1 records the atomic initial migration, and unexpected nonempty/unrecognized databases or future schema versions are refused. A transaction creates the initial setup; composite foreign keys enforce item/category kind and owner membership. Amount and month constraints complement Rust typed UUID validation and exact decimal-to-cent conversion. No live database is opened by Tauri yet. Subsequent migrations must add monthly reviews and revisioned actuals; the UI must not enable real SQLite persistence until import, recovery and native command tests pass.


## Physical migration 002 (DEV-003.2 legacy import and upgrade safety)

`002_legacy_import.sql` adds the singleton import marker with household FK, exact source SHA-256, explicit effective month and import timestamp. Current `user_version=2`; a fresh database applies both ordered migrations in one transaction. For schema v1, hold a reserved write lock, snapshot via SQLite online backup using a separate read-only source connection (including committed WAL data), verify integrity/application ID/version, then apply migration and version update atomically. Snapshot stored next to DB under `backups/` with unique filename; preserve it after failed upgrades. A failed backup prevents schema changes. Tests include a restore into a separate temporary database, not an interactive restore workflow.

Native import accepts exact legacy JSON, validates all fields (expenses may be absent for old versions), resolves owner names unambiguously, parses decimal lexemes without binary floating-point rounding, creates stable IDs and per-kind Uncategorized categories, and treats imported entries as monthly expected amounts from the explicitly supplied month. A private, no-overwrite SHA-256-named raw JSON file is verified before writing. Transaction inserts setup and marker, rereads the values and relationships for equality, and commits only if verified. Identical raw bytes and month are idempotent; changed bytes/month or a preexisting unrelated household are conflicts. Invalid data requires user correction; no silent trimming, rounding or repair. Original legacy storage is never cleared. Caller supplies trusted paths; Tauri adapter and migration confirmation are still pending. Backup files are not application-level encrypted, and general staged recovery/interactive restore remains a release gate.
