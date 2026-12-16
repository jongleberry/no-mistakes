DROP TABLE parent;
DROP TABLE analyst.parent;
CREATE TABLE analyst.src(active boolean);
ALTER TABLE IF EXISTS src RENAME TO parent;
ALTER TABLE public.child INHERIT parent;
ALTER TABLE analyst.parent ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.child;
