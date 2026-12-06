CREATE TABLE partitioned_key (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE key_leaf PARTITION OF partitioned_key DEFAULT;
CREATE TABLE partitioned_ref (id integer REFERENCES partitioned_key);
CREATE TABLE leaf_ref (id integer REFERENCES key_leaf);
ALTER TABLE partitioned_key DROP CONSTRAINT partitioned_key_pkey CASCADE;

CREATE TABLE included_key (id integer, payload text, PRIMARY KEY (id) INCLUDE (payload));
CREATE TABLE included_ref (id integer REFERENCES included_key);
ALTER TABLE included_key DROP COLUMN payload CASCADE;

CREATE TABLE ambiguous_key (id integer, payload text, PRIMARY KEY (id) INCLUDE (payload));
CREATE UNIQUE INDEX alternative_key ON ambiguous_key (id);
CREATE TABLE ambiguous_ref (id integer REFERENCES ambiguous_key);
ALTER TABLE ambiguous_key DROP COLUMN payload CASCADE;

CREATE TABLE untouched_key (id integer PRIMARY KEY);
CREATE TABLE untouched_ref (id integer REFERENCES untouched_key);
