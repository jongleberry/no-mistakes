CREATE DOMAIN public.item_id AS integer;

CREATE SCHEMA IF NOT EXISTS conditional_items;
SET search_path TO conditional_items, public;
CREATE TABLE public.conditional_cast (CHECK (NULL::item_id IS NULL));

DO $$
BEGIN
    IF current_setting('search_path') = 'public' THEN
        CREATE SCHEMA optional_items;
    END IF;
END
$$;
SET search_path TO optional_items, public;
CREATE TABLE public.optional_cast (CHECK (NULL::item_id IS NULL));

BEGIN;
CREATE SCHEMA rolled_back_items;
ROLLBACK;
SET search_path TO rolled_back_items, public;
CREATE TABLE public.rolled_back_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA opaque_items;
CREATE TYPE opaque_items.old_status AS ENUM ('open');
ALTER TYPE opaque_items.old_status RENAME TO item_id;
SET search_path TO opaque_items, public;
CREATE TABLE public.opaque_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA extension_items;
CREATE EXTENSION citext WITH SCHEMA extension_items;
CREATE DOMAIN public.citext AS text;
SET search_path TO extension_items, public;
CREATE TABLE public.extension_cast (CHECK (NULL::citext IS NULL));

CREATE SCHEMA composite_items;
CREATE TYPE composite_items.item_id AS (value integer);
SET search_path TO composite_items, public;
CREATE TABLE public.composite_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA range_items;
SET search_path TO range_items, public;
CREATE TYPE item_span AS RANGE (SUBTYPE = integer, MULTIRANGE_TYPE_NAME = item_id);
CREATE TABLE public.range_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA procedure_items;
CREATE PROCEDURE public.install_item_domain()
LANGUAGE sql AS 'CREATE DOMAIN procedure_items.item_id AS integer';
CALL public.install_item_domain();
SET search_path TO procedure_items, public;
CREATE TABLE public.procedure_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA row_items;
CREATE TABLE row_items.item_id (value integer);
SET search_path TO row_items, public;
CREATE TABLE public.row_type_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA view_items;
CREATE VIEW view_items.item_id AS SELECT 1 AS value;
SET search_path TO view_items, public;
CREATE TABLE public.view_type_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA fresh_items;
SET search_path TO fresh_items, public;
CREATE DOMAIN other_id AS integer;
CREATE TABLE public.fresh_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA creation_path_items;
SET search_path TO missing_items, creation_path_items, public;
CREATE DOMAIN item_id AS integer;
SET search_path TO creation_path_items, public;
CREATE TABLE public.creation_path_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA opaque_prefix;
ALTER DOMAIN public.item_id SET SCHEMA opaque_prefix;
CREATE DOMAIN public.item_id AS integer;
SET search_path TO opaque_prefix, public;
CREATE TABLE public.unparsed_cast (CHECK (NULL::item_id IS NULL));

BEGIN;
CREATE SCHEMA committed_items;
COMMIT;
SET search_path TO committed_items, public;
CREATE TABLE public.committed_cast (CHECK (NULL::item_id IS NULL));
