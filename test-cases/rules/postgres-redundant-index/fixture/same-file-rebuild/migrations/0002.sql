-- Remove staging_rows entirely: the table is gone at the end.
CREATE TABLE staging_rows (
  id uuid PRIMARY KEY,
  payload text
);
CREATE INDEX staging_rows_id_idx ON staging_rows (id);
DROP TABLE staging_rows;
