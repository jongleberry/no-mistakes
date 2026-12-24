-- A source of the generated arbiter in second position.
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = ($1, $2);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = ROW($1, $2);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = (SELECT $1, $2);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = (EXCLUDED.a, EXCLUDED.b);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = ROW(EXCLUDED.*);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = (1, DEFAULT);
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT ON CONSTRAINT g_k_key DO UPDATE SET (a, b) = ($1, $2);
-- A subscript reads the arbiter while the list moves its source.
INSERT INTO g (a, b) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, b) = (1, 2), arr[g.k] = 1;
-- The arbiter column itself in second position.
INSERT INTO p (a, k) VALUES ($1, $2) ON CONFLICT (k) DO UPDATE SET (a, k) = ($1, $2);
INSERT INTO e (a, b, email) VALUES ($1, $2, $3) ON CONFLICT (b, lower(email)) DO UPDATE SET (a, b) = ($1, $2);
-- A trigger on the second column.
INSERT INTO r (id, a, b) VALUES ($1, $2, $3) ON CONFLICT (id) DO UPDATE SET (a, b) = (EXCLUDED.a, EXCLUDED.b);
-- Each column is judged with its own value.
INSERT INTO p (k, a, b) VALUES ($1, $2, $3) ON CONFLICT (k) DO UPDATE SET (a, b) = (b, a);
INSERT INTO p (k, a, b) VALUES ($1, $2, $3) ON CONFLICT (k) DO UPDATE SET (a, b) = (EXCLUDED.a, p.b + 1);
