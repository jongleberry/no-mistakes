-- whole-column writes
INSERT INTO foo (id, values) VALUES (1, '{1,2}')
ON CONFLICT (values) DO UPDATE SET values = EXCLUDED.values;
INSERT INTO bar (id, values) VALUES (1, '{1,2}')
ON CONFLICT (id) DO UPDATE SET values = EXCLUDED.values
WHERE bar.values IS DISTINCT FROM EXCLUDED.values;
-- a column list that starts with a subscript
INSERT INTO foo (id, values) VALUES (1, '{1,2}')
ON CONFLICT (id) DO UPDATE SET (values[1], n) = (2, 3);
-- the same list after another assignment
INSERT INTO foo (id, values) VALUES (1, '{1,2}')
ON CONFLICT (id) DO UPDATE SET n = 3, (values[1], grid) = (2, '{4}');
