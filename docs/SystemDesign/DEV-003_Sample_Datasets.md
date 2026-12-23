# DEV-003 sample household catalog

Status: **initial SQLite configuration fixtures implemented (DEV-003.2)**. The dashboard's one-click demo selector and 12-month actual histories are later DEV-003 deliverables. Fixtures are completely fictional; do not use any private household records.

The bundled catalog is `src-tauri/crates/finance-core/fixtures/demo-households.json`. Each scenario contains permanent deterministic UUIDs, members, categorized expected income/expense items, ownership and scheduling configuration. The reference month is fixed at June 2027 for deterministic tests (not today's month).

| Scenario ID | Situation | Expected income | Expected expenses | Expected net |
| --- | --- | ---: | ---: | ---: |
| single-income | One earner, monthly bills | $5,200 | $4,000 | +$1,200 |
| dual-income | Two earners, shared and individual items | $9,200 | $6,200 | +$3,000 |
| deficit | Recurring expenses exceed take-home income | $5,500 | $6,200 | −$700 |
| irregular | Freelance income, one-time bonus and repair, annual insurance | $4,950 | $4,300 | +$650 |
| empty | Household shell, no financial setup | Not configured | Not configured | Not configured |

The empty scenario has no financial items (zero scheduled totals), not a confirmed $0 actual month. The irregular scenario has expected July 2027 income of $4,200 and expenses of $2,450; June 2028 includes annual insurance again but not the one-time bonus or repair.

## Developer seed command

From the repository root, with Rust installed:

```sh
cargo run --locked --manifest-path src-tauri/Cargo.toml -p finance-core --example seed_demos
```

This creates five SQLite files in a **new, unique OS temporary directory** and prints its location. It never changes localStorage or reads/writes your real household database. Each file is initialized via the same schema and repository as the integration tests. For now, the application still uses localStorage and cannot load these databases in its UI.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml -p finance-core
```

Fixture tests reopen real files, verify all records and IDs, verify independent reference-month expected totals, and prove seeding other database files does not alter a separate synthetic "real" database. Reference totals are a test oracle, not a claimed production reporting engine.

## Next stages

- DEV-003.2: validate migration/backup/restore on disposable fixture copies; keep real and demo data paths separate.
- DEV-003.3–4: extend each populated scenario to 12 months of confirmed synthetic history and projections using actual review/version structures; include salary changes, zero/missing amounts, archived items, corrections, shared versus individual ownership and expected totals for each month.
- DEV-003.4–5: expose a clear demo selector and demo-only reset; ensure data never merges with or overwrites the actual household. Reuse catalog for reporting and UI regression tests, then visualize in dashboard.
