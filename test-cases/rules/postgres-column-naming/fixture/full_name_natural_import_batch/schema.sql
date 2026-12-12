CREATE TABLE rows (
  import_batch_id text
);

CREATE TABLE import_batches (
  import_batch_id text
);

ALTER TABLE import_batches ADD UNIQUE (import_batch_id);
ALTER TABLE rows ADD CONSTRAINT fk FOREIGN KEY (import_batch_id) REFERENCES import_batches (import_batch_id);
