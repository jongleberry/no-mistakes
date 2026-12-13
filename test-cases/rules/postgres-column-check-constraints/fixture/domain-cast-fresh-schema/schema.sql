CREATE SCHEMA archive;

CREATE DOMAIN public.item_id AS integer;
CREATE FUNCTION public.valid_id(value public.item_id) RETURNS integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1';

SET search_path TO archive, public;
SELECT CURRENT_TIMESTAMP(3);
SELECT * FROM coalesce(1, 2);
SELECT * FROM unnest(ARRAY[1], ARRAY[2]);
CREATE TABLE public.items (
    id integer,
    item_count integer,
    CONSTRAINT items_count_nonnegative CHECK (
        item_count >= 0 AND public.valid_id(id::item_id) > 0
    )
);

DROP FUNCTION public.valid_id(public.item_id) CASCADE;
