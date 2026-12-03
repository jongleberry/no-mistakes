CREATE SCHEMA occupied_schema;
CREATE SCHEMA independent_schema;

CREATE TABLE occupied_schema.parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE occupied_schema.child_id_idx (id integer);
CREATE SEQUENCE occupied_schema.child_id_idx1;
CREATE INDEX child_id_idx2 ON occupied_schema.child_id_idx (id);

CREATE INDEX parent_first ON occupied_schema.parent (id);
CREATE INDEX parent_second ON occupied_schema.parent (id);
CREATE TABLE occupied_schema.child
    PARTITION OF occupied_schema.parent FOR VALUES FROM (0) TO (10);
CREATE TABLE independent_schema.child
    PARTITION OF occupied_schema.parent FOR VALUES FROM (10) TO (20);
CREATE INDEX parent_third ON occupied_schema.parent (id);

CREATE TABLE occupied_schema.named_parent (id integer UNIQUE) PARTITION BY RANGE (id);
CREATE TABLE occupied_schema.named_child (id integer, CONSTRAINT named_child_id_key CHECK (id > 0));
ALTER TABLE occupied_schema.named_parent ATTACH PARTITION occupied_schema.named_child DEFAULT;
