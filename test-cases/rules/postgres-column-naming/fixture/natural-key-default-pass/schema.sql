CREATE TABLE rows (
  source_import_batch_id text
);

CREATE TABLE markers (
  import_batch_code text
);

CREATE TABLE import_batches (
  source_import_batch_id text,
  import_batch_code text
);

ALTER TABLE import_batches ADD UNIQUE (source_import_batch_id);
ALTER TABLE import_batches ADD UNIQUE (import_batch_code);
ALTER TABLE rows ADD CONSTRAINT fk FOREIGN KEY (source_import_batch_id) REFERENCES import_batches (source_import_batch_id);
ALTER TABLE markers ADD CONSTRAINT fk FOREIGN KEY (import_batch_code) REFERENCES import_batches (import_batch_code);
