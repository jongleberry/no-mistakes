-- an index on a lasting table makes this a schema script
CREATE TEMP TABLE staging (id int);
CREATE INDEX ON unrelated (id);
INSERT INTO items (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT items_derived_key DO UPDATE SET a = EXCLUDED.a;
