CREATE TABLE s3_uploads (
  id bigint PRIMARY KEY,
  path text NOT NULL,
  note text,
  slug text GENERATED ALWAYS AS (lower(path)) STORED,
  CONSTRAINT s3_uploads_slug_key UNIQUE (slug)
);
INSERT INTO s3_uploads (id, path, note) VALUES (1, 'First', 'seed')
ON CONFLICT ON CONSTRAINT s3_uploads_slug_key DO UPDATE SET note = EXCLUDED.note;
INSERT INTO s3_uploads (id, path) VALUES (2, 'Second')
ON CONFLICT ON CONSTRAINT s3_uploads_slug_key DO UPDATE SET path = EXCLUDED.path;
