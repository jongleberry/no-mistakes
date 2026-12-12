CREATE SCHEMA app;
CREATE TABLE app.items (tags text[]);
BEGIN;
SAVEPOINT keep_columns;
DROP ROUTINE IF EXISTS app.retired() CASCADE;
ROLLBACK TO SAVEPOINT keep_columns;
COMMIT;
