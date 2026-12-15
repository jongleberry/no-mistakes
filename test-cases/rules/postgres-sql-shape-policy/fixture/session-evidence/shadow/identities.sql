ALTER TABLE items ALTER COLUMN active TYPE integer USING active::integer;
CREATE TEMP TABLE items (active integer);
SET search_path TO public, pg_temp, pg_catalog;
SELECT COUNT(active) FROM items;

CREATE TABLE public.old_orders (active integer);
SET search_path TO analyst, public;
ALTER TABLE old_orders RENAME TO orders;
SELECT COUNT(active) FROM public.orders;

BEGIN;
DROP TABLE public.orders;
SET LOCAL search_path TO public, analyst;
ALTER TABLE old_orders RENAME TO orders;
SELECT COUNT(active) FROM public.orders;
ROLLBACK;
