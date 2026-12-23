CREATE TABLE s (id integer, other integer, a integer[], CONSTRAINT s_key UNIQUE (id));
-- declared above in this file
INSERT INTO s (id, other, a) VALUES (1, 1, ARRAY[1, 0])
ON CONFLICT ON CONSTRAINT s_key DO UPDATE SET a[s.id] = 2;
