-- a named constraint
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT c_key DO UPDATE SET a[c.id:c.tenant] = EXCLUDED.a;
-- outside the named constraint
INSERT INTO c (tenant, id, n, a) VALUES (1, 1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT c_key DO UPDATE SET a[c.n:c.n] = EXCLUDED.a;
