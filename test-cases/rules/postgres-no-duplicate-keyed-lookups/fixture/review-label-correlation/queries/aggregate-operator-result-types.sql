SELECT pg_catalog.sum('a'::public.token = 'b'::public.token);
SELECT pg_catalog.sum(1 = 1);
SELECT pg_catalog.max('a'::text = 'b'::text);
SELECT sum(p.k = (1)::bigint) FROM (VALUES (1), (2)) p(k);
SELECT sum(p.a > 1 AND p.b > 2) FROM (VALUES (1, 2)) p(a, b);
SELECT max(p.a > 1 OR p.b > 2) FROM (VALUES (1, 2)) p(a, b);
SELECT sum(1 > 0 AND 2 > 1) FROM (VALUES (1)) p(a);
