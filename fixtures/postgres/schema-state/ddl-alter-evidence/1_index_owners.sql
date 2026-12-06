CREATE TABLE promoting_primary (id integer);
CREATE TABLE promoting_unique (code text);
CREATE TABLE known_index_owner (id integer PRIMARY KEY);
CREATE INDEX standalone_index ON known_index_owner (id);
CREATE TABLE unrelated_index_owner (id integer PRIMARY KEY);
