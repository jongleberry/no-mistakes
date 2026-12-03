CREATE TABLE parent (id integer PRIMARY KEY);
CREATE TABLE referencing (parent_id integer REFERENCES parent);
ALTER TABLE parent RENAME TO renamed;

CREATE TABLE source (id integer);
CREATE TABLE inherited (id integer);
ALTER TABLE inherited INHERIT source;
ALTER TABLE source ADD COLUMN payload text;

CREATE TABLE partitioned (id integer) PARTITION BY RANGE (id);
CREATE TABLE partition_one PARTITION OF partitioned FOR VALUES FROM (0) TO (10);
CREATE UNIQUE INDEX parent_only_idx ON ONLY partitioned (id);

CREATE TABLE unknown_partition PARTITION OF omitted_parent FOR VALUES FROM (0) TO (10);

CREATE TABLE formats (plain bpchar, fixed bpchar(2), a integer, b integer CHECK (a > b), CHECK (a > 0));
