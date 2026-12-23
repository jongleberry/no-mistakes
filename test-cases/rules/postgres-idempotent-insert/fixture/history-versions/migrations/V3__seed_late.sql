ALTER TABLE late ADD COLUMN note text;
-- late_key arrives in V10
INSERT INTO late (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT late_key DO UPDATE SET a = EXCLUDED.a;
