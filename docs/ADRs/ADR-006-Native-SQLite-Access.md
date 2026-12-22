# ADR-006 — Native SQLite access and local isolation

- Status: Accepted architectural direction, implementation compatibility gate in DEV-003.2
- Date: 2026-12-22
- Supersedes: Prisma ORM in the original master v1.0 technical stack.

## Decision

Use the existing Tauri Rust process for a narrow typed command API, backed by a repository/service boundary and SQLite in the resolved per-user application data directory. Evaluate bundled `rusqlite` on the native Mac target as the first implementation choice, with locked dependencies and explicit SQL migrations. No extra Node process or network service at runtime. The frontend receives validated DTOs and does not send arbitrary SQL or file paths.

Keep demo databases separate from real data; switch using a closed set of native dataset identifiers, never a frontend-provided arbitrary path. Use a temporary database per test. A reset action accepts demo identifiers only. Re-check existing disabled CSP and capabilities before introducing database commands. Do not claim encryption at rest; encryption is a deferred product decision.

## Alternatives

- Prisma: attractive TypeScript models and migrations, but its normal client runtime is Node/Bun/Deno rather than the Tauri browser webview. A sidecar would increase packaging/runtime complexity.
- Tauri SQL plugin: convenient direct queries and migrations, but exposes a broader SQL API to the webview. Narrow domain commands better enforce integrity and isolate real/demo data.
- Native Rust SQLite: keeps database access in the existing host; concise SQL/repository boundary and real integration tests. Requires Rust expertise and native build/locking/error handling.

## Verification

Prove the selected crate compiles with the Tauri version on macOS, can create/reopen disposable SQLite files, enforce constraints, run atomic migrations and recover from errors. If the spike fails, document alternatives and revise the ADR before changing implementation.

References: [Tauri commands](https://v2.tauri.app/develop/calling-rust/), [Tauri SQL plugin](https://v2.tauri.app/plugin/sql/), [rusqlite](https://docs.rs/crate/rusqlite/latest), [Prisma Client](https://www.prisma.io/docs/orm/v7/prisma-client).
