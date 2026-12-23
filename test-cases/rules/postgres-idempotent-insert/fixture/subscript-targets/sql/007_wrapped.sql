DO $$
BEGIN
  INSERT INTO foo (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET values[foo.values[1]] = 2;
  INSERT INTO foo (id) VALUES (2) ON CONFLICT (id) DO UPDATE SET values[1] = 2;
  INSERT INTO foo (id) VALUES (3) ON CONFLICT (id) DO UPDATE SET (n, values[foo.n]) = (1, 2);
  INSERT INTO foo (id) VALUES (4) ON CONFLICT (id) DO UPDATE SET (n, values[1]) = (1, 2);
  EXECUTE 'INSERT INTO foo (id) VALUES (5) ON CONFLICT (id) DO UPDATE SET values[foo.n] = 2';
  EXECUTE 'INSERT INTO foo (id) VALUES (6) ON CONFLICT (id) DO UPDATE SET values[1] = 2';
END $$;
WITH saved AS (
  INSERT INTO foo (id) VALUES (7) ON CONFLICT (id) DO UPDATE SET values[foo.n] = 2 RETURNING id
)
SELECT id FROM saved;
WITH saved AS (
  INSERT INTO foo (id) VALUES (8) ON CONFLICT (id) DO UPDATE SET values[1] = 2 RETURNING id
)
SELECT id FROM saved;
