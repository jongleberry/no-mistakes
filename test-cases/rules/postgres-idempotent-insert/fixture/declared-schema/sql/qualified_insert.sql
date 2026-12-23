CREATE TABLE loads (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT loads_d_key UNIQUE (derived)
);
INSERT INTO app.loads (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT loads_d_key DO UPDATE SET a = EXCLUDED.a;
