INSERT INTO afterwards (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT afterwards_key DO UPDATE SET a = EXCLUDED.a;
CREATE TABLE afterwards (a int, derived int GENERATED ALWAYS AS (a + 1) STORED);
ALTER TABLE afterwards ADD CONSTRAINT afterwards_key UNIQUE (derived);
