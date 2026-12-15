CREATE TABLE public.origin_flags (active boolean);
BEGIN;
CREATE TABLE public.copied_flags (LIKE public.origin_flags);
ALTER TABLE public.copied_flags ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.copied_flags;
COMMIT;
ALTER TABLE public.origin_flags ALTER COLUMN active TYPE integer USING active::integer;

CREATE TABLE public.quantities (old_qty integer);
BEGIN;
ALTER TABLE public.quantities RENAME COLUMN old_qty TO qty;
ALTER TABLE public.quantities ADD COLUMN IF NOT EXISTS qty boolean;
SELECT COUNT(qty) FROM public.quantities;
COMMIT;

CREATE TABLE public.numbers (amount integer);
BEGIN;
CREATE TABLE public.copied_numbers (LIKE public.numbers);
ALTER TABLE public.copied_numbers ADD COLUMN IF NOT EXISTS amount integer;
SELECT COUNT(amount) FROM public.copied_numbers;
COMMIT;

BEGIN;
ALTER TABLE public.base ALTER COLUMN active TYPE integer USING active::integer;
CREATE TABLE public.copied (LIKE public.src);
ALTER TABLE public.copied ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.copied;
ALTER TABLE public.base ALTER COLUMN active TYPE boolean USING active <> 0;
ALTER TABLE public.src INHERIT public.base;
COMMIT;

BEGIN;
ALTER TABLE public.parent ALTER COLUMN flag TYPE boolean USING flag <> 0;
ALTER TABLE public.child ADD COLUMN IF NOT EXISTS flag integer;
SELECT COUNT(flag) FROM public.child;
ROLLBACK;

BEGIN;
ALTER TABLE public.items RENAME COLUMN old_flag TO flag;
ALTER TABLE public.items ADD COLUMN IF NOT EXISTS flag boolean;
SELECT COUNT(flag) FROM public.items;
ALTER TABLE public.items ALTER COLUMN flag TYPE integer USING flag::integer;
COMMIT;
