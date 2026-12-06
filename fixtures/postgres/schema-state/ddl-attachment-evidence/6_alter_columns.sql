ALTER TABLE IF EXISTS absent_columns ADD COLUMN payload text;
ALTER TABLE IF EXISTS absent_constraint ADD CONSTRAINT positive CHECK (id > 0);

CREATE TABLE column_parent (id integer);
CREATE TABLE column_child () INHERITS (column_parent);
ALTER TABLE ONLY column_child ADD COLUMN local_only text;
ALTER TABLE column_parent ADD COLUMN IF NOT EXISTS id serial;

CREATE TABLE serial_owner (payload text);
ALTER TABLE serial_owner ADD COLUMN generated_id serial;
