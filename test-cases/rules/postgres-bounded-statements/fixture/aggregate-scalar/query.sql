SELECT count(*), public.make_pair(count(*)) FROM public.items;
SELECT count(*), (public.make_pair(count(*))).* FROM public.items;
SELECT 1 FROM public.items ORDER BY public.make_pair(count(*));
SELECT DISTINCT ON (public.make_pair(count(*))) count(*) FROM public.items;
SELECT count(*), public.many(count(*)) FROM public.items;
SELECT count(*), public.make_pair(public.many(count(*))) FROM public.items;
SELECT count(*), public.unknown_fn(count(*)) FROM public.items;
SELECT count(*), public.make_pair(count(*)), generate_series(1::bigint, count(*)) FROM public.items;
SELECT count(*), public.generate_series('a', 'b') FROM public.items;
