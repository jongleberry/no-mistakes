SELECT setval('public.items_seq', 1);
SELECT count(*) FROM public.items;
SELECT set_config('work_mem', '64MB', false);
SELECT * FROM generate_series(1, 3);
SELECT pg_catalog.now();
