CREATE TABLE visible_parent (id int, CONSTRAINT local_positive CHECK (id > 0));
ALTER TABLE visible_parent ADD CONSTRAINT expected_fk FOREIGN KEY (id) REFERENCES external_keys (id);
CREATE TABLE visible_child () INHERITS (visible_parent);

CREATE TABLE column_parent (id int NOT NULL, serial_number int);
ALTER TABLE column_parent ADD CONSTRAINT extra_exclusion EXCLUDE USING btree (serial_number WITH =);
CREATE TABLE column_child () INHERITS (column_parent);
ALTER TABLE column_parent ALTER COLUMN id DROP NOT NULL;
ALTER TABLE column_child ALTER COLUMN id SET NOT NULL;
CREATE TABLE separate (id int);
