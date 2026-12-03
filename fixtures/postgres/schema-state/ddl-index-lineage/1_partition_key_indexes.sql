CREATE TABLE naming_parent (id integer) PARTITION BY RANGE (id);
CREATE INDEX z_first ON naming_parent (id); CREATE INDEX a_second ON naming_parent (id);
CREATE TABLE naming_child PARTITION OF naming_parent DEFAULT PARTITION BY RANGE (id);
CREATE TABLE naming_leaf PARTITION OF naming_child DEFAULT;
DROP INDEX z_first;

CREATE TABLE reuse_parent (id integer) PARTITION BY RANGE (id);
CREATE INDEX reuse_parent_idx ON reuse_parent (id);
CREATE TABLE reuse_child (id integer);
CREATE INDEX z_child_first ON reuse_child (id);
CREATE INDEX a_child_second ON reuse_child (id);
ALTER TABLE reuse_parent ATTACH PARTITION reuse_child DEFAULT;

CREATE TABLE nullable_parent (id integer, code text, UNIQUE NULLS NOT DISTINCT (id, code)) PARTITION BY RANGE (id);
CREATE TABLE nullable_child (id integer, code text, UNIQUE (id, code));
ALTER TABLE nullable_parent ATTACH PARTITION nullable_child DEFAULT;
ALTER TABLE nullable_parent RENAME CONSTRAINT nullable_parent_id_code_key TO nullable_root_key;
