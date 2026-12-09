SELECT pg_catalog.sum('a'::public.token = 'b'::public.token);
SELECT pg_catalog.sum(1 = 1);
SELECT pg_catalog.max('a'::text = 'b'::text);
SELECT sum(p.k = (1)::bigint) FROM (VALUES (1), (2)) p(k);
