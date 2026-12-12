CREATE TABLE accounts (id bigint PRIMARY KEY);
-- no-mistakes-disable-next-line postgres-column-naming: legacy archive template
CREATE TABLE account_archive (LIKE missing_accounts INCLUDING ALL);
