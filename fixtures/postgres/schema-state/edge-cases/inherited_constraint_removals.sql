CREATE TABLE inheritance_left (id integer CONSTRAINT positive_id CHECK (id > 0), payload integer);
CREATE TABLE inheritance_right (id integer CONSTRAINT positive_id CHECK (id > 0), payload integer);
CREATE TABLE inheritance_shared () INHERITS (inheritance_left, inheritance_right);
CREATE TABLE inheritance_local (id integer CONSTRAINT positive_id CHECK (id > 0), payload integer)
  INHERITS (inheritance_shared);
CREATE TABLE inheritance_leaf () INHERITS (inheritance_shared);

ALTER TABLE ONLY inheritance_left DROP COLUMN payload;
ALTER TABLE inheritance_left DROP CONSTRAINT positive_id;
ALTER TABLE inheritance_right DROP CONSTRAINT positive_id;

CREATE TABLE constraint_reference (id integer PRIMARY KEY);
CREATE TABLE constraint_partition (
  id integer,
  FOREIGN KEY (id) REFERENCES constraint_reference (id),
  CONSTRAINT constraint_partition_pk PRIMARY KEY (id)
) PARTITION BY RANGE (id);
CREATE TABLE constraint_partition_mid PARTITION OF constraint_partition
  FOR VALUES FROM (0) TO (100) PARTITION BY RANGE (id);
CREATE TABLE constraint_partition_leaf PARTITION OF constraint_partition_mid FOR VALUES FROM (0) TO (100);
CREATE TABLE constraint_partition_consumer (id integer REFERENCES constraint_partition (id));

ALTER TABLE constraint_partition RENAME CONSTRAINT constraint_partition_id_fkey TO partition_ref;
ALTER TABLE constraint_partition DROP CONSTRAINT partition_ref;
ALTER TABLE constraint_partition DROP CONSTRAINT constraint_partition_pk CASCADE;
