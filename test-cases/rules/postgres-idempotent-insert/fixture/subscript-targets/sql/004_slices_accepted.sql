-- two literal bounds
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1:2] = '{5,6}';
-- an upper bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[:2] = '{5,6}';
-- a lower bound
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1:] = '{5,6}';
-- no bounds
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[:] = '{5,6}';
-- an EXCLUDED bound and value
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[EXCLUDED.id:2] = EXCLUDED.values;
-- nested
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET grid[1:2][1:1] = '{{1},{1}}';
-- the whole column is still a self-assignment
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values = foo.values;
