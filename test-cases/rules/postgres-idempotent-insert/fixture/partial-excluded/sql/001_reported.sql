-- a slice written into the arbiter column
INSERT INTO foo (id, values) VALUES (1, '{1,2}')
ON CONFLICT (values) DO UPDATE SET values[2:3] = EXCLUDED.values;
-- an expression arbiter
INSERT INTO foo (id, n, grid) VALUES (1, 2, '{1,2}')
ON CONFLICT (id, array_length(grid, 1)) DO UPDATE SET grid[1] = EXCLUDED.grid;
-- its group check: the other column of the expression is written only in part
INSERT INTO foo (id, n, grid) VALUES (1, 2, '{1,2}')
ON CONFLICT (id, coalesce(n, cardinality(grid))) DO UPDATE SET n = EXCLUDED.n, grid[1] = EXCLUDED.grid;
-- a named constraint
INSERT INTO foo (id, values) VALUES (1, '{1,2}')
ON CONFLICT ON CONSTRAINT foo_values_key DO UPDATE SET values[2:3] = EXCLUDED.values;
-- the guard compares the whole column, which the slice does not write
INSERT INTO bar (id, values) VALUES (1, '{1,2}')
ON CONFLICT (id) DO UPDATE SET values[1:1] = EXCLUDED.values
WHERE bar.values IS DISTINCT FROM EXCLUDED.values;
