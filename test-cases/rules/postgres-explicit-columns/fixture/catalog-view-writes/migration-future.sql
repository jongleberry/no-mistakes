CREATE TABLE public.future_items (id integer NOT NULL);
ALTER TABLE public.future_items ADD COLUMN generated_note integer GENERATED ALWAYS AS (id + 1) STORED;
