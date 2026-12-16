SET search_path TO analyst, pg_temp;
DROP TABLE parent;
CREATE SCHEMA staging;
SET search_path TO staging, public;
CREATE TABLE parent(active boolean);
SET search_path TO public, analyst;
ALTER TABLE public.child INHERIT parent;
ALTER TABLE public.parent ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.child;
