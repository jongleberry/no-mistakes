CREATE TABLE required_columns (id integer CONSTRAINT required_before NOT NULL);
ALTER TABLE required_columns RENAME CONSTRAINT required_before TO required_after;
