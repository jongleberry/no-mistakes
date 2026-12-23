-- the constraint's column
INSERT INTO m (id, other, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT m_key DO UPDATE SET a[m.id] = 2;
-- another column
INSERT INTO m (id, other, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT m_key DO UPDATE SET a[m.other] = 2;
-- a constraint nobody declares
INSERT INTO m (id, other, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT nobody_key DO UPDATE SET a[m.id] = 2;
