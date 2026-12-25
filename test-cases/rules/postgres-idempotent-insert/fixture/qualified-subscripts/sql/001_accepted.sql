-- the table name
INSERT INTO t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id] = 2;
-- the alias
INSERT INTO t AS x (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[x.id] = 2;
-- schema.table.column when the insert names the schema
INSERT INTO public.t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[public.t.id] = 2;
-- the table name alone, when the insert names a schema
INSERT INTO public.t (id, a) VALUES (1, ARRAY[1, 0])
ON CONFLICT (id) DO UPDATE SET a[t.id] = 2;
-- quoted names
INSERT INTO "T" ("Id", a) VALUES (1, ARRAY[1, 0])
ON CONFLICT ("Id") DO UPDATE SET a["T"."Id"] = 2;
-- an element of the conflict column
INSERT INTO t (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[t.k[1]] = 2;
INSERT INTO t AS x (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[x.k[1]] = 2;
INSERT INTO public.t (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[public.t.k[1]] = 2;
-- an element of a slice
INSERT INTO t (k, a) VALUES (ARRAY[1], ARRAY[1, 0])
ON CONFLICT (k) DO UPDATE SET a[(t.k[1:1])[1]] = 2;
-- a field of the composite conflict column
INSERT INTO t (c, a) VALUES (ROW(1)::pos, ARRAY[1, 0])
ON CONFLICT (c) DO UPDATE SET a[(t.c).id] = 2;
