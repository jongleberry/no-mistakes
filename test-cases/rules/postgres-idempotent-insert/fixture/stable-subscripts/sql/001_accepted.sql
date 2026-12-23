-- the conflict column
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id] = 2;
-- an element of an EXCLUDED array
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[EXCLUDED.a[1]] = 2;
-- an EXCLUDED column
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[EXCLUDED.id] = 2;
-- an EXCLUDED element at a stable index
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[EXCLUDED.a[t.id]] = 2;
-- in COALESCE
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[COALESCE(EXCLUDED.a[1], t.id)] = 2;
-- in GREATEST
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[GREATEST(t.id, 1)] = 2;
-- arithmetic
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id + 1] = 2;
-- signed
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[- EXCLUDED.id + 3] = 2;
-- an integer cast
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id::integer] = 2;
-- slice bounds
INSERT INTO t (id, n, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id:EXCLUDED.a[1]] = EXCLUDED.a;
-- a composite key
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT (tenant, id) DO UPDATE SET a[c.id] = 2, n = EXCLUDED.n;
-- the other key column
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT (tenant, id) DO UPDATE SET a[c.tenant] = 2;
-- a named constraint
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT c_key DO UPDATE SET a[c.id:c.tenant] = EXCLUDED.a;
-- a plain column beside an index expression
INSERT INTO e (id, email, a) VALUES (1, 'x', ARRAY[1, 0])
ON CONFLICT (id, lower(email)) DO UPDATE SET a[e.id] = 2;
-- a generated arbiter whose source stays
INSERT INTO g (n, a) VALUES (0, ARRAY[1, 0])
ON CONFLICT (slot) DO UPDATE SET a[g.slot] = 2;
-- a quoted column
INSERT INTO q ("Id", id, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ("Id") DO UPDATE SET a[q."Id"] = 2;
