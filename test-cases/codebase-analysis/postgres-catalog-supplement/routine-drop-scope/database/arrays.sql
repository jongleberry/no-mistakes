CREATE SCHEMA app;
CREATE TABLE app.items (tags text[]);
DROP ROUTINE IF EXISTS warehouse.archive.legacy() RESTRICT;
