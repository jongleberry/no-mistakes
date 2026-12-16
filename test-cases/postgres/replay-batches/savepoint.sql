CREATE TABLE app.orders (id int);
CREATE TABLE audit.orders (id int);
CREATE TABLE app.unrelated (id int);
BEGIN;
SAVEPOINT before_rename;
ALTER TABLE orders RENAME TO archived;
CREATE TABLE app.later (id int);
ROLLBACK TO before_rename;
COMMIT;
