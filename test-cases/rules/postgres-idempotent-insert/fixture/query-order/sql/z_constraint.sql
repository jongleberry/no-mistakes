-- a constraint on the generated column
INSERT INTO items (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT items_derived_key DO UPDATE SET a = EXCLUDED.a;
-- a clean constraint
INSERT INTO items (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT items_pkey DO UPDATE SET a = EXCLUDED.a;
