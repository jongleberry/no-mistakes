CREATE TABLE drop_index_root (id integer) PARTITION BY RANGE (id);
CREATE TABLE drop_index_leaf PARTITION OF drop_index_root DEFAULT;
CREATE UNIQUE INDEX drop_index_root_id ON drop_index_root (id);
CREATE TABLE drop_index_refs_leaf (id integer REFERENCES drop_index_leaf (id));
CREATE TABLE drop_index_unrelated (id integer PRIMARY KEY);
CREATE TABLE drop_index_refs_unrelated (id integer REFERENCES drop_index_unrelated (id));

DROP INDEX drop_index_root_id CASCADE;
