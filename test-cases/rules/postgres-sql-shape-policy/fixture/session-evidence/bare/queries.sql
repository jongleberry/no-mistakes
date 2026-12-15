BEGIN;
ALTER TABLE audit.items ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.items;
SELECT COUNT(active) FROM audit.items;
ROLLBACK;

BEGIN;
ALTER TABLE public.items ALTER COLUMN other TYPE boolean USING other <> 0;
SET LOCAL search_path TO "$user", public;
ALTER TABLE items ALTER COLUMN other TYPE integer USING other::integer;
SELECT COUNT(other) FROM public.items;
ALTER TABLE public.items ALTER COLUMN other TYPE integer USING other::integer;
SELECT COUNT(other) FROM public.items;
ROLLBACK;

BEGIN;
ALTER TABLE public.items ALTER COLUMN active TYPE integer USING active::integer;
SET LOCAL search_path TO "$user", public;
ALTER TABLE items ALTER COLUMN active TYPE integer USING active::integer;
SELECT COUNT(active) FROM public.items;
ROLLBACK;

BEGIN;
ALTER TABLE public.items ALTER COLUMN active TYPE integer USING active::integer;
ALTER TABLE public.items RENAME COLUMN active TO old_active;
ALTER TABLE public.items RENAME COLUMN replacement TO active;
SELECT COUNT(active) FROM public.items;
SELECT COUNT(old_active) FROM public.items;
ALTER TABLE public.items ALTER COLUMN other TYPE boolean USING other <> 0;
ALTER TABLE public.items RENAME COLUMN other TO converted;
ALTER TABLE public.items RENAME COLUMN counter TO other;
SELECT COUNT(other) FROM public.items;
SELECT COUNT(converted) FROM public.items;
ROLLBACK;

BEGIN;
SET LOCAL search_path TO missing_inventory, public;
ALTER TABLE items RENAME COLUMN active TO moved;
SELECT COUNT(moved) FROM public.items;
ROLLBACK;

BEGIN;
SET LOCAL search_path TO missing_inventory, public;
ALTER TABLE items RENAME COLUMN counter TO total;
SELECT COUNT(total) FROM public.items;
ROLLBACK;

BEGIN;
DROP TABLE public.items;
CREATE TABLE public.items (active integer, other boolean);
ALTER TABLE public.items RENAME COLUMN active TO total;
SELECT COUNT(total) FROM public.items;
SELECT COUNT(other) FROM public.items;
ROLLBACK;
SELECT COUNT(active) FROM public.items;
