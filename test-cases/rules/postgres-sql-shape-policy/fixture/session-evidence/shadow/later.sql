SET search_path TO analyst, public;
BEGIN;
ALTER TABLE orders ADD COLUMN flagged boolean;
ALTER TABLE items ALTER COLUMN active TYPE integer USING active::integer;
SET LOCAL search_path TO public;
SELECT COUNT(flagged) FROM public.orders;
SELECT COUNT(active) FROM public.items;
ROLLBACK;

BEGIN;
SET LOCAL search_path TO missing_inventory, public;
ALTER TABLE orders ADD COLUMN flagged boolean;
SELECT COUNT(flagged) FROM public.orders;
ROLLBACK;

BEGIN;
DROP TABLE analyst.items;
ALTER TABLE items ADD COLUMN flagged boolean;
SELECT COUNT(flagged) FROM public.items;
ROLLBACK;

BEGIN;
CREATE TABLE IF NOT EXISTS analyst.orders (active boolean);
ALTER TABLE orders ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.orders;
ROLLBACK;

BEGIN;
SET LOCAL search_path TO "$user", public;
ALTER TABLE orders ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.orders;
ROLLBACK;

BEGIN;
CREATE TABLE analyst.orders (active boolean);
ALTER TABLE public.items INHERIT analyst.orders;
SET LOCAL search_path TO public, analyst;
ALTER TABLE orders ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.items;
ROLLBACK;

BEGIN;
SET LOCAL search_path TO analyst, public;
CREATE TABLE orders (active integer);
SELECT COUNT(active) FROM public.orders;
ROLLBACK;
