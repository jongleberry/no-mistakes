CREATE TABLE jobs (
  id uuid NOT NULL,
  updated_at timestamptz NOT NULL,
  email text NOT NULL
) PARTITION BY RANGE (updated_at);
