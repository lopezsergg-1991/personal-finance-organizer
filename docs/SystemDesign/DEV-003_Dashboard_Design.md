# DEV-003 Dashboard and user experience design

Status: requirements approved; UI implementation begins in DEV-003.5.

- A persistent desktop sidebar with Dashboard, Household, Income, Expenses, Monthly Review and Settings.
- Summary cards for selected month income, expenses and net cash flow; include clear Actual vs Projected views and indication of missing/unconfirmed review data. Show currency and month in context.
- Six-to-twelve month income vs expense and net cash flow trends, category expense breakdown, member filters and drilldown to contributing records. Include accessible data table equivalents for charts, not color-only meaning.
- Household by default, individual member filters include that member's own entries only; household-shared items appear once in combined totals.
- Modern macOS-inspired visual hierarchy; native desktop resizing, consistent typography, spacing, buttons, forms, tables, focus states, light/dark contrast and keyboard navigation. Avoid fabricated financial data in actual mode.
- Settings exposes local storage location, backup/restore information, an unmistakable demonstration mode switch, reset only for demo data, and clear error/recovery states.
- Monthly review proposes recurring expected values; explicit confirmation, including zero, records actuals. Preserve unfinished review progress and support earlier months and revisions.

Use sample datasets with known expected totals to validate display, negative/zero values, empty and incomplete states. Implement shared UI components where beneficial, preserving onboarding navigation and entry management functionality.
