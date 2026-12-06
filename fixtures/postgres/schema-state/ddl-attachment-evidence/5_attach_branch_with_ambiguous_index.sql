CREATE TABLE attach_parent (id integer) PARTITION BY RANGE (id);
CREATE INDEX attach_parent_idx ON attach_parent (id);
CREATE TABLE attach_branch (id integer) PARTITION BY RANGE (id);
CREATE TABLE attach_leaf PARTITION OF attach_branch DEFAULT;
CREATE INDEX attach_candidate ON attach_branch (id pg_catalog.int4_ops);
ALTER TABLE attach_parent ATTACH PARTITION attach_branch DEFAULT;

CREATE TABLE propagate_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE propagate_branch PARTITION OF propagate_parent DEFAULT PARTITION BY RANGE (id);
CREATE TABLE propagate_leaf PARTITION OF propagate_branch DEFAULT;
CREATE INDEX propagate_candidate ON propagate_branch (id pg_catalog.int4_ops);
CREATE INDEX propagate_parent_idx ON propagate_parent (id);

CREATE TABLE unaffected_indexes (id integer PRIMARY KEY);
