ALTER TABLE public.child INHERIT app.public.parent;
ALTER TABLE app.public.parent RENAME TO renamed;
ALTER TABLE public.renamed ADD COLUMN flag boolean;
SELECT count(flag) FROM public.child;
