CREATE SCHEMA app;
CREATE TABLE app.items (item_id integer PRIMARY KEY, label text);
DROP ROUTINE IF EXISTS legacy.retired() RESTRICT;
