CREATE SCHEMA audit;
CREATE TABLE public.t (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
SELECT * FROM public.t WHERE g = 'x';
ALTER TABLE public.t SET SCHEMA audit;
SELECT * FROM audit.t WHERE g = 'x';
DROP TABLE audit.t;
