CREATE TABLE alias_input (a integer, b integer);
CREATE VIEW renamed_input AS SELECT y FROM alias_input AS s(x, y);
CREATE VIEW unchanged_input AS SELECT a FROM alias_input;
ALTER TABLE alias_input DROP COLUMN b CASCADE;
