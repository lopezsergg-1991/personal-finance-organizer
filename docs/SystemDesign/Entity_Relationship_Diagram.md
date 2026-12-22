# Entity Relationship Diagram — v1.1 / DEV-003

Conceptual model; the physical SQL schema and foreign keys are specified in DEV-003.2. One database contains one household.

```mermaid
erDiagram
    HOUSEHOLD ||--o{ MEMBER : contains
    HOUSEHOLD ||--o{ CATEGORY : defines
    HOUSEHOLD ||--o{ FINANCIAL_ITEM : owns
    FINANCIAL_ITEM ||--|{ ITEM_VERSION : configured_by
    CATEGORY ||--o{ ITEM_VERSION : classifies
    MEMBER o|--o{ ITEM_VERSION : owns_if_individual
    HOUSEHOLD ||--o{ MONTHLY_REVIEW : reviews
    MONTHLY_REVIEW ||--o{ MONTHLY_VALUE : confirms
    FINANCIAL_ITEM ||--o{ MONTHLY_VALUE : records
    ITEM_VERSION ||--o{ MONTHLY_VALUE : historical_attribution
```

A null member ID in an item version explicitly means shared household ownership. Each financial item has an immutable direction (Income or Expense). Effective months select configurations for projections; monthly values preserve confirmed amount and historical attribution via immutable revisions (item + month + revision). Reports choose the latest confirmed revision; no history is removed by archiving. Schema migrations and legacy import marker are infrastructure, not household entities.

See [Database Design Specification](Database_Design_Specification.md).
