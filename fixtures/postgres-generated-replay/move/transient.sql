CREATE SCHEMA audit;
CREATE TABLE public.t (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE scratch (x int);
BEGIN;
ALTER TABLE public.t SET SCHEMA audit;
SET search_path TO public, audit;
SELECT * FROM t WHERE t.g = 'x';
ROLLBACK;
SELECT * FROM public.t WHERE g = 'x';
