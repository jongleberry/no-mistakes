CREATE SCHEMA archive;
CREATE DOMAIN public.item_id AS integer;
CREATE DOMAIN archive.item_id AS integer;

SET search_path TO public;
CREATE FUNCTION public.valid_id(value item_id) RETURNS integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1';

CREATE TABLE public.items (
    id integer,
    item_count integer DEFAULT public.valid_id(1::item_id),
    retained_count integer DEFAULT 0,
    CONSTRAINT item_count_nonnegative CHECK (
        item_count >= 0 AND public.valid_id(id::item_id) > 0
    ),
    CONSTRAINT retained_count_nonnegative CHECK (retained_count >= 0)
);
CREATE INDEX items_valid_id_idx ON public.items (public.valid_id(id::item_id));
CREATE INDEX items_valid_count_idx ON public.items (item_count)
    WHERE public.valid_id(id::item_id) > 0;
CREATE INDEX items_id_idx ON public.items (id);

SET search_path TO archive, public;
DROP FUNCTION public.valid_id(public.item_id) CASCADE;
