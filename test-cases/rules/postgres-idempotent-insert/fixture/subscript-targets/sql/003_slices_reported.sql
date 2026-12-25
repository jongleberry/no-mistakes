-- the lower bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[foo.n:2] = '{5,6}';
-- the upper bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1:foo.n] = '{5,6}';
-- only an upper bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[:foo.n] = '{5,6}';
-- only a lower bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[foo.n:] = '{5,6}';
-- a nested slice
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET grid[1:2][foo.n:2] = '{{1},{1}}';
-- a slice of itself shifts elements
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[2:3] = foo.values;
-- a slice of itself through COALESCE
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[2:3] = COALESCE(foo.values, '{1,2}');
