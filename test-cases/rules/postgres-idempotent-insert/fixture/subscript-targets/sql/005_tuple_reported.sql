-- a self-dependent subscript
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, values[foo.values[1]]) = (1, 2);
-- a slice bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, grid[1:foo.n]) = (1, '{2}');
-- a self-dependent value
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, values[1]) = (foo.n, foo.values[2]);
-- a subquery value
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, values[1]) = (SELECT 1, 2);
-- a field element with a ROW
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, p.tags[foo.n]) = ROW(1, 2);
-- a list without a subscript is judged column by column too
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET (n, values) = (EXCLUDED.n, EXCLUDED.values);
