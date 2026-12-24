INSERT INTO g (a, c) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, c) = (EXCLUDED.a, EXCLUDED.c);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = (EXCLUDED.a, b);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = ROW(EXCLUDED.a, g.b);
INSERT INTO g (a) VALUES ($1) ON CONFLICT (k) DO UPDATE SET (a) = ROW(EXCLUDED.a);
INSERT INTO g (a, c) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, c) = (1, 2), arr[g.k] = 1;
INSERT INTO p (a, k) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, k) = (EXCLUDED.a, EXCLUDED.k);
INSERT INTO p (a, k) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (k, a) = (p.k, EXCLUDED.a);
INSERT INTO e (a, b, email) VALUES ($1, $2, $3) ON CONFLICT (b, lower(email)) DO UPDATE SET (a, b) = (EXCLUDED.a, EXCLUDED.b);
INSERT INTO r (id, a, c) VALUES ($1, $2, $3) ON CONFLICT (id) DO UPDATE SET (a, c) = (EXCLUDED.a, EXCLUDED.c);
-- The WHERE clause proves a replay updates nothing, so the trigger cannot re-fire.
INSERT INTO r (id, a, b) VALUES (1, 2, 3) ON CONFLICT (id) DO UPDATE SET (a, b) = (EXCLUDED.a, EXCLUDED.b) WHERE r.b IS DISTINCT FROM EXCLUDED.b;
INSERT INTO p (k, a, b) VALUES ($1, $2, $3) ON CONFLICT (k) DO UPDATE SET (a, b) = (a, p.b);
