CREATE SCHEMA inherited_evidence;
CREATE TYPE inherited_evidence.marker AS ENUM ('ready');
SET search_path TO inherited_evidence;
CREATE TABLE check_parent (id integer);
CREATE TABLE check_child (CONSTRAINT positive_id CHECK (id > 0)) INHERITS (check_parent);
CREATE TABLE check_child_parentheses (CONSTRAINT positive_id CHECK ((id > 0))) INHERITS (check_parent);
ALTER TABLE check_parent ADD CONSTRAINT positive_id CHECK (id > 0);

CREATE TABLE column_parent (id integer);
CREATE TABLE column_child (status inherited_evidence.marker) INHERITS (column_parent);
ALTER TABLE column_parent ADD COLUMN status marker;
