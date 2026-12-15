SET search_path TO "$user", public;
ALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE public.items ADD COLUMN IF NOT EXISTS g integer;
UPDATE public.items SET g = 1;
