SET search_path TO analyst, public;
ALTER TABLE public.child INHERIT parent;
RESET search_path;
ALTER TABLE parent RENAME TO renamed;
ALTER TABLE analyst.renamed ALTER COLUMN active TYPE integer USING active::integer;
SELECT count(active) FROM public.child;
