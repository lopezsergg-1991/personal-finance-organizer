# DEV-002 — Onboarding Entry Management (Interim MVP Design)

## Scope

Allow users to edit or remove household members, income sources, and expense sources in the existing localStorage-based onboarding implementation.

## Data integrity

- Members are currently stored as strings and owners are identified by member name. Renaming a member must update member-owned income and expense references together, without affecting household-owned records.
- Reject blank/duplicate member names (case-insensitive).
- Prevent deleting a member who still owns an income or expense. Users must first edit the owner's financial entries or remove those entries.
- Income/expense edits allow name, monthly amount, and ownership to change; validate that amount is finite and strictly positive and owner exists.
- Use a confirmation prompt before removing a member or financial entry. Show errors in the UI rather than silently ignoring rejected actions.

## Important architectural limitation

The **long-term approved design** requires stable UUID identity and Active/Inactive/Archived lifecycle; financial history must not be permanently deleted. The existing MVP data shape has neither stable IDs nor monthly historical records. In this *interim onboarding-only implementation*, a user-confirmed "Delete" removes an unversioned setup entry from its array. **Do not apply destructive removal to historical MonthlyValues or production financial records.** Before enabling monthly reviews/history, replace these interim deletions with archiving and migrate member names/owner references to stable IDs. This is an explicit temporary gap, not a change to the approved historical-preservation principle.

## Testing

- Pure service tests: member rename cascades references; duplicate/blank guards; member delete guard; correct entry update/delete; invalid amount/owner rejection.
- Component tests: editing an entry using the UI; cancel edit; confirmation of removal; blocked member removal and visible errors; persisted state and unchanged unrelated entries.
- Manual Tauri checks: reload persistence, button placement and navigation, wrong-owner behavior, dialog confirmation.
