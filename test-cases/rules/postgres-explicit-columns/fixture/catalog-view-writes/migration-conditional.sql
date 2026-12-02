ALTER TABLE public.conditional_items ADD COLUMN IF NOT EXISTS note integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.conditional_items SET note = 1 WHERE id = 1;
UPDATE public.conditional_items SET stored_note = 1 WHERE id = 1;
ALTER TABLE public.conditional_items ADD COLUMN IF NOT EXISTS stored_note integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.conditional_items SET stored_note = 1 WHERE id = 1;
CREATE TABLE IF NOT EXISTS public.items (id integer);
UPDATE public.items SET doubled = 10 WHERE id = 1;
