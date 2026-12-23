-- wrapped in a cast
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[random()::integer] = 2;
-- wrapped in arithmetic
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[random()::integer + EXCLUDED.id] = 2;
-- the call itself
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[nextval('s')] = 2;
