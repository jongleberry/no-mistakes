CREATE TABLE owner_table (id integer PRIMARY KEY, counter bigint);
CREATE SEQUENCE owned_counter OWNED BY owner_table.counter;
ALTER SEQUENCE owned_counter OWNED BY NONE;
CREATE TEMP SEQUENCE transient_counter;
ALTER TABLE owner_table ADD COLUMN seq_id bigserial;
ALTER TABLE owner_table ALTER COLUMN counter SET DEFAULT nextval('owned_counter');
ALTER TABLE owner_table ADD CONSTRAINT owner_counter_positive CHECK (counter > 0) NOT VALID;
ALTER TABLE owner_table VALIDATE CONSTRAINT owner_counter_positive;
CREATE INDEX owner_counter_positive_idx ON owner_table (counter) WHERE counter > 0;
CREATE INDEX ON owner_table ((counter + 1));
CREATE TABLE index_control (id integer);
CREATE INDEX index_control_idx ON index_control (id);
DROP SEQUENCE owned_counter CASCADE;

CREATE TABLE key_parent (id integer PRIMARY KEY);
CREATE UNIQUE INDEX explicit_key ON key_parent (id);
CREATE TABLE key_child (parent_id integer REFERENCES key_parent (id));
DROP INDEX public.explicit_key CASCADE;
