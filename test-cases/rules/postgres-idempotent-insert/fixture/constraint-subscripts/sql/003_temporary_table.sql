CREATE TEMPORARY TABLE h (id integer, other integer, a integer[], CONSTRAINT h_key UNIQUE (id));
-- the temporary table's own constraint is not read
INSERT INTO h (id, other, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT h_key DO UPDATE SET a[h.id] = 2;
-- the hidden permanent table's column
INSERT INTO h (id, other, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT h_key DO UPDATE SET a[h.other] = 2;
