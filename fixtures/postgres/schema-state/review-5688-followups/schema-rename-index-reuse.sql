CREATE TABLE app.a (id integer);
CREATE INDEX shared_idx ON app.a (id);
ALTER SCHEMA app RENAME TO archived;
CREATE TABLE app.b (id integer);
CREATE INDEX shared_idx ON app.b (id);
DROP INDEX app.shared_idx;
CREATE TABLE app.a (id integer);
DROP TABLE IF EXISTS pg_temp.missing_temp;
