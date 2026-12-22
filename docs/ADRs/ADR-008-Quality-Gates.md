# ADR-008 — Quality gates and test isolation

- Status: Accepted
- Date: 2026-12-22

## Decision

Automated tests are written with each behavior change. Keep Vitest frontend and UI integration tests. Add native Rust unit and real SQLite integration tests with filesystem reopen, transactions, migrations, integrity and recovery. Use fictional deterministic datasets, unique temporary database directories and injectable calendar months. Never access real household files from tests or CI.

GitHub Actions should execute npm ci, npm test and npm run build, plus locked Rust check/test on a macOS runner. No unnecessary manual app-launch tests in headless CI; the user performs real Tauri desktop acceptance on the milestone branch. CI does not imply native UI qualification. A passing test count alone is not release approval.

## Alternatives

Relying on manual checks misses repeatable regressions; mocking every SQLite call misses actual constraints and transactions. A small shared contract and real SQLite fixtures give targeted confidence without forcing every UI test to start Tauri.

## Release gate

All required CI jobs are green, independently calculated financial fixture totals agree, unit/integration/regression tests and production/native builds pass, manual Mac acceptance is recorded, docs updated and user approves the merge. Configure required branch checks once their names and first runs are known (repository administration may require owner action).
