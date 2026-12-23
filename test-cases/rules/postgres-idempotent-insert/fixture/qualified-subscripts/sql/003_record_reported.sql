DO $$
DECLARE r record;
BEGIN
  SELECT id, k INTO r FROM queue ORDER BY random() LIMIT 1;
  INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
  ON CONFLICT (id) DO UPDATE SET a[r.id] = 2;
  INSERT INTO t (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
  ON CONFLICT (k) DO UPDATE SET a[r.k[1]] = 2;
  INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
  ON CONFLICT (id) DO UPDATE SET a[(r).id] = 2;
END
$$;
