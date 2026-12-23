# DEV-003 qualification plan

Design/coverage baseline: DEV-002 exact application source `9127485` — 37/37 tests across 10 files and production TypeScript/Vite build passed in isolated Linux. User accepted the native workflow; actual terminal output was not supplied. PR #2 merged. Do not conflate DEV-002 baseline with unimplemented DEV-003 features.

## Risk-driven test matrix

| Requirement | Automated coverage / oracle | Increment |
| --- | --- | --- |
| Currency | Parse 0.01, 1250.99, max-safe integer boundaries; reject negative, extra decimal digits, overflow, exponent and invalid string; verify 0.1+0.2 represented by 30 cents | 2–4 |
| UUID/ownership | Same display name/rename retains identity; database rejects orphan and wrong-household refs; shared item included once; archive member with active owned items blocked | 2–4 |
| Durable persistence | Real SQLite temp file, create/write/close/reopen; force constraint and I/O failures and ensure no success or partial writes | 2 |
| Legacy import | Missing expenses array, malformed JSON, unknown/ambiguous owner, legacy amount precision; exact valid import, deliberate rollback, duplicate retry, original retained | 2 |
| Schema upgrade | Empty DB, previous schema fixtures, repeated migration, failure transaction, checksum/version mismatch, backup and restore verification | 2 |
| Recurrence and history | Monthly/annual/one-time, Dec→Jan, effective salary change, canceled item, reassigned owner; prior confirmed values unchanged | 3–4 |
| Actual vs projected | Confirmed zero vs missing, draft incomplete, no auto-confirmation, skip month, earlier monthly review, explicit correction revision not double-counted | 3–6 |
| Reporting | Independent fixture arithmetic, household and owner/category filters, month boundaries, positive/negative/zero net, incomplete status; UI summary matches drilldown | 4–5 |
| Demo isolation | Deterministic seed; switch/reset changes only disposable demo DB; no real-file writes; mode labels | 4–5 |
| UI + onboarding regression | Create/edit/cancel/archive, tab and keyboard focus, readable charts/accessible tables, empty/loading/error states, original navigation and persistence behavior | 5–6 |
| Native Mac acceptance | Retrieve existing legacy synthetic data, restart, verify migration/reporting, complete review, switch/reset demo, simulate offline mode and check no runtime networking | 7 |

### Known accounting fixture

Expected cents must be independently hardcoded, not derived from the same production helper that is tested.

- Member A income 600025; member B income 400075.
- Shared mortgage 300050; member A expense 25025; member B expense 10025.
- Household expected income 1000100, expenses 335100, net 665000.
- A member income 600025, expenses 25025, net 575000; B income 400075, expenses 10025, net 390050.
- Shared-only expenses 300050; member expenses plus shared expenses reconcile to household total.
- Use the fixture for service, DB aggregation and rendered dashboard acceptance where appropriate.

## CI and local execution

- Frontend: `npm ci`, `npm test`, `npm run build` (Node 24).
- Native: `cargo check --locked --manifest-path src-tauri/Cargo.toml` and `cargo test --locked --manifest-path src-tauri/Cargo.toml`, on macOS after frontend build. Run `cargo test --locked --manifest-path src-tauri/Cargo.toml -p finance-core` for portable filesystem SQLite tests and `cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace` for macOS qualification. The 24 portable core tests are implemented and passed on Linux (2026-12-22), including ten new legacy import/upgrade/backup tests. Coverage includes exact source backup, validation, idempotency/conflicts, rollback after injected late SQL/verification or schema failure, WAL-aware backup, isolated restore and blocked/corrupted backup handling. Full Tauri localStorage-to-native integration, interactive restore, macOS acceptance, reporting and new UI tests remain future coverage.
- Native packaging and user workflows: `npm run tauri build` when appropriate and `npm run tauri dev` on the user's Mac. No genuine user financial data in testing.
- Record exact commit and results in PROJECT_STATUS.md. CI workflow execution and protected branch required checks are separate from merely committing YAML; confirm initial runs and request owner configuration when needed.

Each increment has its own exit criteria in PROJECT_STATUS.md. Do not merge DEV-003 until all implemented features and milestone acceptance have been verified.
