CREATE TABLE accounts (id bigint PRIMARY KEY);
CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1));
ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1;
CREATE SCHEMA audit;
CREATE TABLE audit.account_archive (LIKE audit.legacy_template INCLUDING ALL);
