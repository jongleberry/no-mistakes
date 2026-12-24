CREATE TABLE users (
  id uuid PRIMARY KEY,
  name text,
  email text,
  state text NOT NULL,
  cents bigint NOT NULL,
  seen_at timestamptz,
  settings jsonb,
  visits integer NOT NULL DEFAULT 0
);
CREATE TABLE tags (id uuid PRIMARY KEY, name text UNIQUE, label text);
