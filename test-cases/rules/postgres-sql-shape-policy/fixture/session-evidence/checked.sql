BEGIN;
ALTER TABLE public.reused RENAME COLUMN active TO enabled;
ALTER TABLE public.reused RENAME COLUMN total TO amount;
SELECT COUNT(enabled) FROM public.reused;
SELECT COUNT(amount) FROM public.reused;
COMMIT;

BEGIN;
ALTER TABLE public.reused ALTER COLUMN enabled TYPE integer USING enabled::integer;
ALTER TABLE public.reused ALTER COLUMN amount TYPE boolean USING amount <> 0;
COMMIT;
BEGIN;
ALTER TABLE public.reused RENAME COLUMN enabled TO visible;
ALTER TABLE public.reused RENAME COLUMN amount TO selected;
SELECT COUNT(visible) FROM public.reused;
SELECT COUNT(selected) FROM public.reused;
COMMIT;

BEGIN;
ALTER TABLE public.parent ALTER COLUMN active TYPE integer USING active::integer;
COMMIT;
BEGIN;
ALTER TABLE public.parent RENAME COLUMN active TO enabled;
SELECT COUNT(enabled) FROM public.parent;
COMMIT;

ALTER TABLE public.reused ALTER COLUMN visible TYPE boolean USING visible <> 0;
ALTER TABLE public.reused ALTER COLUMN selected TYPE integer USING selected::integer;
SELECT COUNT(visible) FROM public.reused;
SELECT COUNT(selected) FROM public.reused;
BEGIN;
ALTER TABLE public.reused ALTER COLUMN visible TYPE integer USING visible::integer;
SELECT COUNT(visible) FROM public.reused;
ROLLBACK;
SELECT COUNT(visible) FROM public.reused;

ALTER TABLE public.reused ALTER COLUMN visible TYPE integer USING visible::integer;
DROP TABLE public.reused;
CREATE TABLE IF NOT EXISTS public.reused (visible boolean, selected integer);
SELECT COUNT(visible) FROM public.reused;
SELECT COUNT(selected) FROM public.reused;
CREATE TABLE IF NOT EXISTS public.reused (visible integer, selected boolean);
SELECT COUNT(visible) FROM public.reused;
SELECT COUNT(selected) FROM public.reused;
SET search_path TO public;
CREATE TABLE IF NOT EXISTS reused (visible integer);
SELECT COUNT(visible) FROM public.reused;
