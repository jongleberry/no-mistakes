INSERT INTO public.items SELECT * FROM source_rows;
ALTER TABLE public.items ADD COLUMN note integer GENERATED ALWAYS AS (quantity + 1) STORED;
INSERT INTO public.items SELECT * FROM source_rows;
UPDATE public.items SET doubled = 10 WHERE id = 1;
