CREATE TABLE accounts (id bigint PRIMARY KEY);
CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1));
ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1;
DROP TABLE accounts;
CREATE TABLE accounts (id bigint PRIMARY KEY);
