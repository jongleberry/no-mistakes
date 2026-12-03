CREATE SCHEMA path_case;
SELECT pg_catalog.set_config('search_path','path_case',false)::text;
CREATE TABLE cast_projection (id integer);
DISCARD ALL;
CREATE TABLE reset_projection (id integer);

CREATE TYPE rename_type AS ENUM ('ok');
CREATE TABLE rename_type_owner (current_value rename_type);
ALTER TYPE rename_type RENAME TO renamed_type;

CREATE TABLE rename_parent (id integer PRIMARY KEY);
CREATE TABLE existing_reference (id integer REFERENCES rename_parent (id));
ALTER TABLE rename_parent RENAME COLUMN id TO new_id;
CREATE TABLE implicit_reference (id integer REFERENCES rename_parent);

CREATE TABLE only_index_uncertain (id integer PRIMARY KEY);
CREATE INDEX uncertain_index ON only_index_uncertain (id);
SELECT pg_catalog.set_config('search_path','public',false) WHERE true;
DROP INDEX uncertain_index;
