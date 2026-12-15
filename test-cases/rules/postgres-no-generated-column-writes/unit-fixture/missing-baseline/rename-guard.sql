ALTER TABLE public.reuse RENAME COLUMN g TO computed;
UPDATE public.reuse SET computed = 1;
ALTER TABLE public.reuse ADD COLUMN IF NOT EXISTS computed int GENERATED ALWAYS AS (id+1) STORED;
ALTER TABLE public.reuse ADD COLUMN g int;
UPDATE public.reuse SET g = 1;
