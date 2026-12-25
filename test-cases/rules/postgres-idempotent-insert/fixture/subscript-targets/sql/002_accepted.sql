-- a literal
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1] = 2;
-- a signed literal
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[-1] = 2;
-- an EXCLUDED column
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[EXCLUDED.id] = 2;
-- two literals
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET grid[1][2] = 2;
-- a field
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET p.x = 2;
-- an element of a field
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET p.tags[1] = EXCLUDED.id;
-- a field of an element
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET ps[1].x = 2;
-- several assignments
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET n = 1, values[1] = 2, grid[EXCLUDED.id] = EXCLUDED.n;
-- stable arguments
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[COALESCE(EXCLUDED.n, 1)] = 2;
-- a quoted column
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET "values"[1] = 2;
-- a hexadecimal literal
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[0x1] = 2;
-- a parenthesized literal
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[(1)] = 2;
-- an integer cast of a constant
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1::integer] = 2;
-- arithmetic on constants
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1 + 1] = 2;
