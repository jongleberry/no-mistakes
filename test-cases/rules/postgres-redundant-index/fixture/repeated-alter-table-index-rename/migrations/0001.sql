CREATE TABLE public.items (id integer, value text);
CREATE INDEX items_idx ON public.items (id);
CREATE INDEX items_value_idx ON public.items (value);
ALTER TABLE public.items_idx RENAME TO items_id_idx;
