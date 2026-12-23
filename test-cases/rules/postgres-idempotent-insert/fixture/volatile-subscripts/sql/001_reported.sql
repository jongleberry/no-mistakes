-- wrapped in a cast
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[random()::integer] = 2;
-- wrapped in arithmetic
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[random()::integer + EXCLUDED.id] = 2;
-- the call itself
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[nextval('s')] = 2;
-- inside another function
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[floor(random() * 3)::int] = 2;
-- inside abs
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[abs(random())::int] = 2;
-- inside CASE
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[CASE WHEN EXCLUDED.id > 0 THEN random()::int ELSE 1 END] = 2;
-- a non-integer cast
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[random()::numeric] = 2;
-- the qualified built-in
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[pg_catalog.random()] = 2;
