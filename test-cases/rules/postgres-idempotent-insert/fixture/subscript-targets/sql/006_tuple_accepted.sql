-- literals
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, values[1]) = (1, 2);
-- a ROW with EXCLUDED
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, values[1]) = ROW(EXCLUDED.n, 2);
-- a slice
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, grid[1:2]) = (EXCLUDED.n, '{5,6}');
