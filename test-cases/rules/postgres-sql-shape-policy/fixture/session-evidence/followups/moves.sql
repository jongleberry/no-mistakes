SET search_path TO analyst, public;
ALTER TABLE public.child INHERIT parent;
RESET search_path;
ALTER TABLE parent RENAME TO renamed;
ALTER TABLE analyst.parent RENAME TO actual;
ALTER TABLE analyst.actual ADD COLUMN flag boolean;
SELECT count(flag) FROM public.child;
