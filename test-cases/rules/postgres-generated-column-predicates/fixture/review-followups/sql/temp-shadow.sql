CREATE TABLE public.shadowed (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE shadowed (id text PRIMARY KEY, g text);
ALTER TABLE public.shadowed ADD COLUMN only_permanent text;
SELECT * FROM shadowed WHERE g = 'x';
SELECT * FROM public.shadowed WHERE g = 'x';
DROP TABLE shadowed;
SELECT * FROM public.shadowed WHERE g = 'x';
