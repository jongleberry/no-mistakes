CREATE TABLE unsupported_ddl_target (id integer PRIMARY KEY);
CREATE UNIQUE INDEX unsupported_ddl_expression ON unsupported_ddl_target ((id + 1));
ALTER INDEX unsupported_ddl_expression ALTER COLUMN 1 SET STATISTICS -1;
