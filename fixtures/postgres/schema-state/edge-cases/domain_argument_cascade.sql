CREATE DOMAIN public.item_id AS integer;
CREATE FUNCTION public.identifier(value item_id) RETURNS integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1';
CREATE TABLE public.items (
    id item_id,
    computed integer GENERATED ALWAYS AS (public.identifier(id)) STORED,
    casted integer GENERATED ALWAYS AS (public.identifier(id::item_id)) STORED
);
CREATE TABLE public.unrelated (id integer);
CREATE SCHEMA audit;
CREATE DOMAIN audit.item_id AS bigint;
SET search_path TO audit, public;
DROP FUNCTION public.identifier(public.item_id) CASCADE;
