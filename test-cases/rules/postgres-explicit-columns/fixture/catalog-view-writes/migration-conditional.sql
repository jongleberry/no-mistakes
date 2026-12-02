ALTER TABLE public.conditional_items ADD COLUMN IF NOT EXISTS note integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.conditional_items SET note = 1 WHERE id = 1;
