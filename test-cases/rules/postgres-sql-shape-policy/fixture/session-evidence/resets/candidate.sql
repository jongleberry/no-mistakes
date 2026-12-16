CREATE TABLE IF NOT EXISTS public.source(active integer);
CREATE TABLE analyst.src(active integer);
DROP TABLE analyst.source;
DISCARD ALL;
ALTER TABLE IF EXISTS src RENAME TO source;
SET search_path TO analyst, public;
ALTER TABLE source ALTER COLUMN active TYPE boolean USING active <> 0;
SELECT COUNT(active) FROM public.source;
