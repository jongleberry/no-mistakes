CREATE TABLE import_rows (
  import_batch_id uuid
);

CREATE TABLE import_batches (
  id uuid
);

ALTER TABLE import_batches ADD UNIQUE (id);
ALTER TABLE import_rows ADD CONSTRAINT fk FOREIGN KEY (import_batch_id) REFERENCES import_batches (id);
