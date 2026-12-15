CREATE SCHEMA app;
CREATE TABLE app.items (tags text[]);
DROP ROUTINE IF EXISTS app.retired(IN integer) RESTRICT;
