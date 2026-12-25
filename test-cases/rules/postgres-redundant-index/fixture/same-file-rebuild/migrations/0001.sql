-- Rebuild batch_lines: the drop belongs to the old table.
DROP TABLE IF EXISTS batch_lines;
CREATE TABLE batch_lines (
  batch_id integer,
  line_no integer,
  UNIQUE (batch_id, line_no)
);
CREATE INDEX batch_lines_batch_id_idx ON batch_lines (batch_id);
