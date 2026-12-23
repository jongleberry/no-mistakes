-- the table name an alias replaced
INSERT INTO t AS x (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id] = 2;
INSERT INTO public.t AS x (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[public.t.id] = 2;
-- a name that differs by case from the quoted table
INSERT INTO "T" ("Id", a) VALUES (1, ARRAY[1, 0])
ON CONFLICT ("Id") DO UPDATE SET a[T."Id"] = 2;
-- another table
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[queue.id] = 2;
-- another schema's table with the same name
INSERT INTO public.t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[other.t.id] = 2;
-- a schema the insert does not name
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[public.t.id] = 2;
-- elements and slices of another name's column
INSERT INTO t (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[queue.k[1]] = 2;
INSERT INTO public.t (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[other.t.k[1]] = 2;
INSERT INTO t AS x (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[(t.k[1:1])[1]] = 2;
-- a bare name is ambiguous here unless it is a variable
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[id] = 2;
