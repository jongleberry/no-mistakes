CREATE SCHEMA archive;
CREATE DOMAIN public.item_id AS integer;
CREATE DOMAIN archive.item_id AS integer;

SET search_path TO public;
CREATE FUNCTION public.valid_id(value item_id) RETURNS integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1';

CREATE TABLE public.items (id integer, replaced integer, cleared integer);
ALTER TABLE public.items ADD COLUMN item_count integer DEFAULT public.valid_id(1::item_id);
ALTER TABLE public.items ALTER COLUMN replaced SET DEFAULT public.valid_id(1::item_id);
ALTER TABLE public.items ALTER COLUMN cleared SET DEFAULT public.valid_id(1::item_id);
ALTER TABLE public.items ALTER COLUMN cleared DROP DEFAULT;
ALTER TABLE public.items ADD CONSTRAINT items_check CHECK (public.valid_id(id::item_id) > 0);
CREATE INDEX items_expr_idx ON public.items (public.valid_id(id::item_id));

SET search_path TO archive, public;
CREATE TABLE public.item_children () INHERITS (public.items);
CREATE TABLE public.item_copies (LIKE public.items INCLUDING ALL);
CREATE TABLE public.item_plain (LIKE public.items);
ALTER TABLE public.items ALTER COLUMN replaced SET DEFAULT 0;

DROP FUNCTION public.valid_id(public.item_id) CASCADE;
