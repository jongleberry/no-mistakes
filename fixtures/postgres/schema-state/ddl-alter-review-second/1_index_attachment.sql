CREATE TABLE plain_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE primary_child (id integer PRIMARY KEY);
CREATE UNIQUE INDEX plain_parent_idx ON plain_parent (id);
ALTER TABLE plain_parent ATTACH PARTITION primary_child DEFAULT;

CREATE TABLE keyed_parent (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE unbacked_child (id integer NOT NULL);
CREATE UNIQUE INDEX unbacked_child_idx ON unbacked_child (id);
ALTER TABLE keyed_parent ATTACH PARTITION unbacked_child DEFAULT;

CREATE TABLE distinct_parent (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE unique_child (id integer NOT NULL UNIQUE);
ALTER TABLE distinct_parent ATTACH PARTITION unique_child DEFAULT;

CREATE TABLE immediate_parent (id integer UNIQUE) PARTITION BY RANGE (id);
CREATE TABLE deferrable_child (id integer UNIQUE DEFERRABLE);
ALTER TABLE immediate_parent ATTACH PARTITION deferrable_child DEFAULT;

CREATE TABLE predicate_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE predicate_child PARTITION OF predicate_parent DEFAULT;
CREATE INDEX predicate_existing ON predicate_child (id) WHERE ((id) > (0));
CREATE INDEX predicate_root ON predicate_parent (id) WHERE id > 0;

CREATE TABLE explicit_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE explicit_child PARTITION OF explicit_parent DEFAULT;
ALTER TABLE explicit_child ADD PRIMARY KEY (id);
CREATE UNIQUE INDEX explicit_parent_idx ON ONLY explicit_parent (id);
ALTER INDEX explicit_parent_idx ATTACH PARTITION explicit_child_pkey;
