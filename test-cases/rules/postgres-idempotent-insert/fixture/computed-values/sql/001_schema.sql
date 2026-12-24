CREATE TYPE place AS (city text);
CREATE TABLE users (
  id uuid PRIMARY KEY,
  name text,
  email text,
  state text NOT NULL,
  cents bigint NOT NULL,
  seen_at timestamptz,
  settings jsonb,
  labels text[],
  home place,
  visits integer NOT NULL DEFAULT 0,
  due date
);
CREATE TABLE tags (id uuid PRIMARY KEY, name text UNIQUE, label text);
