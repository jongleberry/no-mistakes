-- a column arbiter
INSERT INTO items (id, a) VALUES (1, 2)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
-- a clean column arbiter
INSERT INTO items (id, a) VALUES (1, 2)
ON CONFLICT (id) DO UPDATE SET a = EXCLUDED.a;
