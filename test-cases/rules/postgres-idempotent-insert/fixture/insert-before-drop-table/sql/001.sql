CREATE TABLE staging_batches (
  id integer PRIMARY KEY,
  label text NOT NULL
);

INSERT INTO staging_batches (id, label)
VALUES (1, 'alpha')
ON CONFLICT (id) DO UPDATE SET label = EXCLUDED.label;

DROP TABLE staging_batches;
