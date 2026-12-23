CREATE TEMP TABLE notes (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT notes_derived_key UNIQUE (derived)
);
INSERT INTO notes (id, a) VALUES (1, 2)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
