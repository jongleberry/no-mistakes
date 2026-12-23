-- the subscript reads the row the update changes
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[foo.values[1]] = 2;
-- a target column
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[foo.n] = 2;
-- an unqualified target column
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[n] = 2;
-- a subquery
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[(SELECT max(n) FROM foo)] = 2;
-- a volatile call
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[nextval('slot_seq')] = 2;
-- a bind parameter, as a value
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[$1] = 2;
-- an expression, as a value
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[n + 1] = 2;
-- the second subscript
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET grid[1][foo.n] = 2;
-- a field of a composite column
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET p.tags[foo.n] = 2;
-- a field after a subscript
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET ps[foo.n].x = 2;
-- the second of several assignments
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET n = 1, values[foo.n] = 2;
-- inside COALESCE
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[COALESCE(EXCLUDED.n, foo.n)] = 2;
-- a quoted column
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET "values"["foo"."n"] = 2;
-- comments around the brackets
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values /* element */ [ foo.n /* index */ ] = 2;
-- another element of the same array
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1] = foo.values[2];
-- a cast subscript, judged as a cast value is
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1::integer] = 2;
-- a computed subscript, judged as a computed value is
INSERT INTO foo (id, values) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET values[1 + 1] = 2;
-- a composite field set from the target row
INSERT INTO foo (id, p) VALUES (1, ROW(1, ARRAY[1]))
ON CONFLICT (id) DO UPDATE SET p.x = foo.n;
