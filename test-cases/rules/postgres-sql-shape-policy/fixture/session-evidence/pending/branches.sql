BEGIN;
DROP TABLE public.items;
DROP TABLE IF EXISTS staging;
CREATE TABLE public.staging (flag integer);
ALTER TABLE IF EXISTS staging RENAME TO items;
CREATE TABLE IF NOT EXISTS public.items (flag boolean);
SELECT COUNT(flag) FROM public.items;
ROLLBACK;
