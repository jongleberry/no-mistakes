INSERT INTO t (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET seen = (SELECT now());
INSERT INTO t (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET (n, seen) = (SELECT 1, now());
