SET search_path TO pg_catalog, public;
CREATE TABLE public.builtin_math (
    item_count integer CHECK (item_count >= 0 AND item_count + 1 <= 100)
);
SET search_path TO public, pg_catalog;
CREATE TABLE public.shadow_math (
    item_count integer CHECK (item_count >= 0 AND item_count + 1 <= 100)
);
SET search_path TO pg_catalog, public;
DROP FUNCTION IF EXISTS public.retired(integer, integer) CASCADE;
