CREATE TABLE widgets (id uuid PRIMARY KEY, label text NOT NULL, created_at timestamptz NOT NULL);
CREATE TABLE parts (id uuid PRIMARY KEY, name text NOT NULL);
