CREATE TABLE indexed_columns (id integer, payload text);
CREATE INDEX index_collision ON indexed_columns (id);
CREATE INDEX IF NOT EXISTS index_collision ON indexed_columns (payload);

CREATE TABLE expression_owner (id integer);
CREATE INDEX ON expression_owner ((id + 1));
