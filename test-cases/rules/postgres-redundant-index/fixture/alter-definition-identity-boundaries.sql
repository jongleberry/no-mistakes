CREATE TABLE public.items (id integer);
CREATE UNIQUE INDEX items_key ON public.items (id);
ALTER TABLE public.items ADD CONSTRAINT items_key UNIQUE USING INDEX items_key;
ALTER TABLE public.items RENAME TO tenant.items;
CREATE TABLE public.other () INHERITS (postgres.public.items);
