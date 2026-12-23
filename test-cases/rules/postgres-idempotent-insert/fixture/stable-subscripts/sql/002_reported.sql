-- an element of the target array
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.a[1]] = 2;
-- a target column
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.n] = 2;
-- an EXCLUDED element at an unstable index
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[EXCLUDED.a[t.n]] = 2;
-- a target element at a stable index
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.a[EXCLUDED.id]] = 2;
-- the conflict column is assigned
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET id = EXCLUDED.id, a[t.id] = 2;
-- assigned in a column list
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, id) = (1, EXCLUDED.id), a[t.id] = 2;
-- a volatile call
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[random()::integer + EXCLUDED.id] = 2;
-- volatile over EXCLUDED
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[nextval('s') + EXCLUDED.id] = 2;
-- an unknown function
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[abs(EXCLUDED.id)] = 2;
-- a cast that is not to an integer
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[EXCLUDED.id::text::integer] = 2;
-- outside the composite key
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT (tenant, id) DO UPDATE SET a[c.n] = 2;
-- outside the named constraint
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT c_key DO UPDATE SET a[c.n:c.n] = EXCLUDED.a;
-- a column inside an index expression
INSERT INTO e (id, email, a) VALUES (1, 'x', ARRAY[1, 0])
ON CONFLICT (id, lower(email)) DO UPDATE SET a[length(e.email)] = 2;
-- a generated arbiter whose source changes
INSERT INTO g (n, a) VALUES (0, ARRAY[1, 0])
ON CONFLICT (slot) DO UPDATE SET n = EXCLUDED.n, a[g.slot] = 2;
-- another column that differs only by case
INSERT INTO q ("Id", id, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ("Id") DO UPDATE SET a[q.id] = 2;
