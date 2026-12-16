CREATE TABLE replaced(active boolean);
SET search_path TO public, analyst;
ALTER TABLE replaced INHERIT new_parent;
ALTER TABLE public.old_parent ADD COLUMN flag boolean;
SELECT count(flag) FROM public.replaced;
