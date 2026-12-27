CREATE TABLE items (code int);
CREATE INDEX items_a ON items (code);
CREATE TABLE app.items (id int PRIMARY KEY, code int);
BEGIN;
DROP INDEX items_a;
