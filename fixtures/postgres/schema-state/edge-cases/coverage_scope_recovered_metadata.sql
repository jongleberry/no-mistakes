CREATE TABLE public.items (id integer);
ALTER TRIGGER old_trigger ON public.items RENAME TO new_trigger;
CREATE POLICY visible_items ON public.items USING (id > 0);
