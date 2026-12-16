ALTER TABLE public.child INHERIT parent;
ALTER TABLE parent RENAME TO renamed;
SELECT count(active) FROM public.child;
ALTER TABLE public.renamed ALTER COLUMN active TYPE integer USING active::integer;
SELECT count(active) FROM public.child;
