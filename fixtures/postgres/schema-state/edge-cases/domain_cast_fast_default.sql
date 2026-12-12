CREATE SCHEMA early_items;
CREATE DOMAIN public.item_id AS integer;
CREATE TABLE public.additions (id integer);
INSERT INTO public.additions VALUES (1);
CREATE FUNCTION public.install_fast_type() RETURNS integer LANGUAGE sql VOLATILE
AS 'CREATE DOMAIN early_items.item_id AS integer; SELECT 1';
CREATE FUNCTION public.fast_default() RETURNS integer LANGUAGE sql STABLE
AS 'SELECT public.install_fast_type()';
SET search_path TO early_items, public;
ALTER TABLE public.additions ADD COLUMN value integer DEFAULT public.fast_default(),
    ADD CONSTRAINT positive_id CHECK (id::item_id > 0);
DROP DOMAIN public.item_id CASCADE;
