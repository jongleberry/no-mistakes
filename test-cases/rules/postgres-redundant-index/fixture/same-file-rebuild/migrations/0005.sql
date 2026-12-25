-- Rebuild ledger_rows: the drop belongs to the old table.
DROP TABLE IF EXISTS ledger_rows;
CREATE TABLE ledger_rows (
  ledger_id integer,
  row_no integer,
  PRIMARY KEY (ledger_id, row_no)
);
CREATE INDEX ledger_rows_ledger_id_idx ON ledger_rows (ledger_id);
