CREATE TABLE op_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE op_child PARTITION OF op_parent DEFAULT;
CREATE UNIQUE INDEX op_existing ON op_child (id pg_catalog.int4_ops);
CREATE UNIQUE INDEX op_root ON op_parent (id);

CREATE TABLE ordering_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE ordering_child PARTITION OF ordering_parent DEFAULT;
CREATE INDEX ordering_existing ON ordering_child (id DESC);
CREATE INDEX ordering_root ON ordering_parent (id ASC);
