CREATE DOMAIN public.item_id AS integer;
CREATE TABLE public.existing_items (original_id integer);

CREATE SCHEMA unsettled_qualified_skip_items;
SET search_path TO unsettled_qualified_skip_items, public;
CREATE OR REPLACE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN unsettled_qualified_skip_items.item_id AS integer; SELECT 1';
DO $$
BEGIN
    IF current_setting('application_name') = 'seed' THEN
        CREATE TABLE IF NOT EXISTS public.existing_items AS SELECT nextval(123);
    END IF;
END
$$;
CREATE TABLE public.unsettled_qualified_skip_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA unsettled_unqualified_ctas_items;
SET search_path TO public;
CREATE OR REPLACE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN unsettled_unqualified_ctas_items.item_id AS integer; SELECT 1';
DO $$
BEGIN
    IF current_setting('application_name') = 'seed' THEN
        CREATE TABLE IF NOT EXISTS existing_items AS SELECT nextval(123);
    END IF;
END
$$;
SET search_path TO unsettled_unqualified_ctas_items, public;
CREATE TABLE public.unsettled_unqualified_ctas_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA unsettled_temp_ctas_items;
SET search_path TO unsettled_temp_ctas_items, public;
CREATE OR REPLACE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN unsettled_temp_ctas_items.item_id AS integer; SELECT 1';
DO $$
BEGIN
    IF current_setting('application_name') = 'seed' THEN
        CREATE TEMP TABLE IF NOT EXISTS unsettled_temp_items AS SELECT nextval(123);
    END IF;
END
$$;
CREATE TABLE public.unsettled_temp_ctas_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA unsettled_new_ctas_items;
SET search_path TO unsettled_new_ctas_items, public;
CREATE OR REPLACE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN unsettled_new_ctas_items.item_id AS integer; SELECT 1';
DO $$
BEGIN
    IF current_setting('application_name') = 'seed' THEN
        CREATE TABLE IF NOT EXISTS public.unsettled_new_items AS SELECT nextval(123);
    END IF;
END
$$;
CREATE TABLE public.unsettled_new_ctas_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA unsettled_dynamic_ctas_items;
SET search_path TO unsettled_dynamic_ctas_items, public;
CREATE OR REPLACE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN unsettled_dynamic_ctas_items.item_id AS integer; SELECT 1';
DO $$
BEGIN
    IF current_setting('application_name') = 'seed' THEN
        EXECUTE 'CREATE TABLE IF NOT EXISTS existing_items AS SELECT nextval(123)';
    END IF;
END
$$;
CREATE TABLE public.unsettled_dynamic_ctas_cast (CHECK (NULL::item_id IS NULL));
