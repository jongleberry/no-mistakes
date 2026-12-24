CREATE TABLE s3_uploads (
  id bigint PRIMARY KEY,
  path text NOT NULL,
  slug text GENERATED ALWAYS AS (lower(path)) STORED,
  created_at timestamptz NOT NULL,
  CONSTRAINT s3_uploads_slug_key UNIQUE (slug)
);
CREATE FUNCTION is_recent(at timestamptz) RETURNS boolean LANGUAGE sql AS 'SELECT at > now() - make_interval(days => 1)';
