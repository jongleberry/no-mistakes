CREATE SCHEMA archive;
CREATE DOMAIN archive.item_id AS integer;
CREATE FUNCTION public.valid_id(value archive.item_id) RETURNS integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1';
