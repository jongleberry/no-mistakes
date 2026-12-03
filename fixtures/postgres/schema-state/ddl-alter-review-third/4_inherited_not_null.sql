CREATE TABLE values_root (id int);
CREATE TABLE values_child (payload int) INHERITS (values_root);
CREATE TABLE values_grandchild () INHERITS (values_child);
ALTER TABLE values_root ADD COLUMN payload int NOT NULL;

CREATE TABLE pk_root (id int);
CREATE TABLE pk_child () INHERITS (pk_root);
ALTER TABLE pk_root ADD PRIMARY KEY (id);

CREATE TABLE index_pk_root (id int);
CREATE TABLE index_pk_child () INHERITS (index_pk_root);
CREATE UNIQUE INDEX index_pk_idx ON index_pk_root (id);
ALTER TABLE index_pk_root ADD PRIMARY KEY USING INDEX index_pk_idx;
