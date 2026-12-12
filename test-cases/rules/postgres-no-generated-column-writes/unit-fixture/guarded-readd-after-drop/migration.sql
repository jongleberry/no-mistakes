UPDATE public.samples SET derived = 2;
UPDATE public.samples SET id = 1;
INSERT INTO public.samples DEFAULT VALUES;
ALTER TABLE public.samples DROP COLUMN derived;
ALTER TABLE public.samples ADD COLUMN derived integer;
UPDATE public.samples SET derived = 2;
ALTER TABLE public.samples DROP COLUMN derived;
ALTER TABLE public.samples ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.samples SET derived = 2;

ALTER TABLE public.controls ADD COLUMN derived integer;
UPDATE public.controls SET derived = 2;
ALTER TABLE public.controls DROP COLUMN derived;
ALTER TABLE public.controls ADD COLUMN IF NOT EXISTS derived integer;
ALTER TABLE public.controls DROP COLUMN derived;
ALTER TABLE public.controls ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.controls SET derived = 2;

UPDATE public.counters SET derived = 2;
ALTER TABLE public.counters DROP COLUMN derived;
ALTER TABLE counters ADD COLUMN derived integer;
UPDATE counters SET derived = 2;
ALTER TABLE counters DROP COLUMN derived;
ALTER TABLE counters ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.counters SET derived = 2;
