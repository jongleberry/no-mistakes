CREATE TEMP TABLE jobs (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT jobs_derived_key UNIQUE (derived)
);
INSERT INTO jobs (id, a) VALUES (1, 2)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
