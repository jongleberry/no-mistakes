CREATE TABLE app.staging (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT staging_d_key UNIQUE (derived)
);
INSERT INTO staging (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT staging_d_key DO UPDATE SET a = EXCLUDED.a;
