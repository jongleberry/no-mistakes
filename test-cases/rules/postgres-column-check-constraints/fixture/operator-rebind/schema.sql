SET search_path TO pg_catalog, public;
CREATE TABLE public.items (
    item_count bigint CHECK (item_count >= 0 AND item_count + 1 <= 100)
);
CREATE TABLE public.guarded (
    safe_count integer CHECK (safe_count IS NULL OR safe_count >= 0)
);
SET search_path TO public, pg_catalog;
ALTER TABLE public.items ALTER COLUMN item_count TYPE integer;
SET search_path TO pg_catalog, public;
DROP FUNCTION IF EXISTS public.retired(integer, integer) CASCADE;
