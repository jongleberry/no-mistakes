CREATE TABLE accounts (
    id bigint NOT NULL,
    "sqlName" text
);
CREATE TABLE account_archive (LIKE missing_accounts INCLUDING ALL);
