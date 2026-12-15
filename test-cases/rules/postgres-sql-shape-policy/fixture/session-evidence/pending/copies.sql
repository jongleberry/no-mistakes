BEGIN;
DROP TABLE public.items;
DROP TABLE IF EXISTS analyst.staging;
CREATE TABLE public.staging (flag boolean);
ALTER TABLE IF EXISTS staging RENAME TO items;
CREATE TABLE IF NOT EXISTS public.items (LIKE public.base);
SELECT COUNT(active) FROM public.items;
SELECT COUNT(other) FROM public.items;
ROLLBACK;
