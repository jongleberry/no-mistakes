CREATE TABLE column_source (
  id integer PRIMARY KEY,
  code integer,
  payload integer,
  generated_payload integer GENERATED ALWAYS AS (payload * 2) STORED,
  CONSTRAINT unique_code_id UNIQUE (code, id),
  CONSTRAINT positive_payload CHECK (payload > 0)
) PARTITION BY RANGE (id);
CREATE TABLE column_source_child PARTITION OF column_source FOR VALUES FROM (0) TO (10);
CREATE INDEX column_source_expression ON column_source ((payload + 1)) WHERE payload > 0;
CREATE INDEX column_source_include ON column_source (id) INCLUDE (payload);
CREATE SEQUENCE column_source_payload_seq OWNED BY column_source.payload;
CREATE TABLE column_consumer (
  lookup integer REFERENCES column_source (id),
  sequence_value bigint DEFAULT nextval('column_source_payload_seq')
);
CREATE VIEW uses_payload AS SELECT src.payload FROM column_source AS src;
CREATE VIEW uses_all_columns AS SELECT src.* FROM column_source AS src;
CREATE VIEW uses_only_id AS SELECT id FROM column_source;
CREATE VIEW uses_payload_indirectly AS SELECT payload FROM uses_payload;
CREATE VIEW ambiguous_column_use AS
  SELECT a.id FROM column_source a JOIN column_source b ON a.id = b.id;

ALTER TABLE column_source RENAME COLUMN id TO source_id;
ALTER TABLE column_source RENAME COLUMN payload TO details;
ALTER TABLE column_source DROP COLUMN details CASCADE;
