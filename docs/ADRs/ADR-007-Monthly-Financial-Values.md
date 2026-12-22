# ADR-007 — Monthly financial values and historical ownership

- Status: Accepted
- Date: 2026-12-22

## Decision

Track net take-home income and monthly summaries, not individual bank transactions. Financial items have stable identity and effective-month versions for amounts, recurrence, category and owner. Use integer USD cents, with checked aggregation; parse decimal user input exactly. Support monthly, annual and one-time recurrence for DEV-003. Annual payments appear in their expected payment month, not as artificial monthly cash outflows.

Projected values are not actuals. Actual records are explicitly confirmed by the user in a monthly review. A confirmed zero differs from missing data, and incomplete reviews must be visibly incomplete. Corrections append revisions; archived items remain available to historical reports. Persist historical owner and category attribution. Household totals count each item exactly once; member filters contain only member-owned entries.

## Alternatives and consequences

A single mutable monthly amount is simpler but loses history; transaction-level accounting is more granular but exceeds the agreed product scope. Effective-dated configuration plus revisioned monthly values enables forecasting and historical comparisons, with additional validation and aggregation requirements.

## Verification

Test amount changes, archived income/expenses, owner reassignments, missing and zero actuals, annual/year boundaries, one-time items, correction revision selection, negative cash flow and independent owner/category totals.
