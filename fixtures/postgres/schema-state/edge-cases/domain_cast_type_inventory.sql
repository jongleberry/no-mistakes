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

CREATE SCHEMA function_items;
CREATE FUNCTION public.install_type() RETURNS void
LANGUAGE sql AS 'CREATE DOMAIN function_items.item_id AS integer';
SELECT public.install_type();
SET search_path TO function_items, public;
CREATE TABLE public.function_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA moved_items;
ALTER VIEW IF EXISTS prior_items.item_id SET SCHEMA moved_items;
SET search_path TO moved_items, public;
CREATE TABLE public.moved_view_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA renamed_items;
ALTER VIEW IF EXISTS prior_items.old_id SET SCHEMA renamed_items;
ALTER VIEW IF EXISTS renamed_items.old_id RENAME TO item_id;
SET search_path TO renamed_items, public;
CREATE TABLE public.renamed_view_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA role_items;
SET search_path TO "$user", public;
CREATE DOMAIN item_id AS integer;
SET search_path TO role_items, public;
CREATE TABLE public.role_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA role_ranges;
SET search_path TO "$user", public;
CREATE TYPE role_span AS RANGE (SUBTYPE = integer, MULTIRANGE_TYPE_NAME = item_id);
SET search_path TO role_ranges, public;
CREATE TABLE public.role_range_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA query_items;
CREATE FUNCTION public.install_query_type() RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN query_items.item_id AS integer; SELECT 1';
CREATE TABLE public.existing_items (original_id integer);
SET search_path TO query_items, public;
CREATE TABLE IF NOT EXISTS public.existing_items AS SELECT public.install_query_type();
CREATE TABLE public.skipped_query_cast (CHECK (NULL::item_id IS NULL));

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM information_schema.tables
        WHERE table_name = 'existing_items' AND table_schema = 'public') THEN
        CREATE TABLE public.existing_items AS SELECT public.install_query_type();
    END IF;
END
$$;
CREATE TABLE public.guarded_query_cast (CHECK (NULL::item_id IS NULL));

CREATE TABLE IF NOT EXISTS public.new_items AS SELECT public.install_query_type();
CREATE TABLE public.executed_query_cast (CHECK (NULL::item_id IS NULL));

CREATE TABLE public.seed_items (id integer);
CREATE FUNCTION public.seed_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    CREATE DOMAIN trigger_items.item_id AS integer;
    RETURN NEW;
END
$$;
CREATE TRIGGER seed_type BEFORE INSERT ON public.seed_items
FOR EACH ROW EXECUTE FUNCTION public.seed_type();
CREATE SCHEMA trigger_items;
INSERT INTO public.seed_items VALUES (1);
SET search_path TO trigger_items, public;
CREATE TABLE public.trigger_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA default_items;
CREATE FUNCTION public.install_default_type() RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN default_items.item_id AS integer; SELECT 1';
SET search_path TO default_items, public;
ALTER TABLE public.seed_items ADD COLUMN IF NOT EXISTS id integer DEFAULT public.install_default_type();
CREATE TABLE public.skipped_default_cast (CHECK (NULL::item_id IS NULL));
ALTER TABLE public.seed_items ADD COLUMN next_id integer DEFAULT public.install_default_type()
    CHECK (next_id::item_id IS NOT NULL),
    ADD CONSTRAINT original_id_check CHECK (id::item_id IS NOT NULL);
CREATE TABLE public.added_default_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA role_query_items;
CREATE FUNCTION public.install_role_type() RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN role_query_items.item_id AS integer; SELECT 1';
SET search_path TO "$user", public;
CREATE TABLE IF NOT EXISTS existing_items AS SELECT public.install_role_type();
SET search_path TO role_query_items, public;
CREATE TABLE public.role_query_cast (CHECK (NULL::item_id IS NULL));

CREATE VIEW public.optional_items_view AS SELECT 1 AS id;
CREATE SCHEMA view_query_items;
CREATE FUNCTION public.install_view_type() RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN view_query_items.item_id AS integer; SELECT 1';
DO $$
BEGIN
    IF current_setting('application_name') = 'batch' THEN
        DROP VIEW public.optional_items_view;
    END IF;
END
$$;
CREATE TABLE IF NOT EXISTS public.optional_items_view AS SELECT public.install_view_type();
SET search_path TO view_query_items, public;
CREATE TABLE public.uncertain_view_cast (CHECK (NULL::item_id IS NULL));

CREATE TABLE public.validation_seed (id integer);
INSERT INTO public.validation_seed VALUES (1);
CREATE SCHEMA materialized_items;
SET search_path TO materialized_items, public;
CREATE FUNCTION public.seed_view() RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN materialized_items.item_id AS integer; SELECT 1';
CREATE VIEW public.unexecuted AS SELECT public.seed_view();
CREATE TABLE public.plain_view_cast (CHECK (NULL::item_id IS NULL));
CREATE MATERIALIZED VIEW public.populated AS SELECT public.seed_view();
CREATE TABLE public.materialized_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA overload_items;
SET search_path TO overload_items, public;
CREATE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN overload_items.item_id AS integer; SELECT 1';
ALTER TABLE public.validation_seed ADD COLUMN sequence_id integer DEFAULT nextval(123);
CREATE TABLE public.overload_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA select_overload_items;
SET search_path TO select_overload_items, public;
CREATE FUNCTION public.setval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN select_overload_items.item_id AS integer; SELECT 1';
SELECT setval(123);
CREATE TABLE public.overload_select_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA ctas_overload_items;
SET search_path TO ctas_overload_items, public;
CREATE FUNCTION public.currval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN ctas_overload_items.item_id AS integer; SELECT 1';
CREATE TABLE public.overload_query_items AS SELECT currval(123);
CREATE TABLE public.overload_ctas_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA skipped_overload_items;
SET search_path TO skipped_overload_items, public;
CREATE OR REPLACE FUNCTION public.nextval(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN skipped_overload_items.item_id AS integer; SELECT 1';
CREATE TABLE IF NOT EXISTS public.existing_items AS SELECT nextval(123);
CREATE TABLE public.skipped_overload_query_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA floor_overload_items;
SET search_path TO floor_overload_items, public;
CREATE FUNCTION public.floor(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN floor_overload_items.item_id AS integer; SELECT 1';
SELECT floor(123);
CREATE TABLE public.floor_overload_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA unnest_overload_items;
SET search_path TO unnest_overload_items, public;
CREATE FUNCTION public.unnest(integer[]) RETURNS SETOF integer LANGUAGE sql
AS 'CREATE DOMAIN unnest_overload_items.item_id AS integer; SELECT 1';
SELECT * FROM unnest(ARRAY[123]);
CREATE TABLE public.unnest_overload_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA ceil_default_items;
SET search_path TO ceil_default_items, public;
CREATE FUNCTION public.ceil(integer) RETURNS integer LANGUAGE sql
AS 'CREATE DOMAIN ceil_default_items.item_id AS integer; SELECT 1';
ALTER TABLE public.validation_seed ADD COLUMN ceiling_id integer DEFAULT ceil(123);
CREATE TABLE public.ceil_default_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA substr_check_items;
SET search_path TO substr_check_items, public;
CREATE FUNCTION public.substr(text) RETURNS text LANGUAGE sql
AS 'CREATE DOMAIN substr_check_items.item_id AS integer; SELECT ''x''';
ALTER TABLE public.validation_seed ADD CONSTRAINT substr_check CHECK (substr('abc') <> '');
CREATE TABLE public.substr_check_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA validation_items;
SET search_path TO validation_items, public;
CREATE FUNCTION public.seed_check(integer) RETURNS boolean LANGUAGE sql
AS 'CREATE DOMAIN validation_items.item_id AS integer; SELECT true';
ALTER TABLE public.validation_seed ADD CONSTRAINT deferred_check CHECK (public.seed_check(id)) NOT VALID;
CREATE TABLE public.not_valid_cast (CHECK (NULL::item_id IS NULL));
ALTER TABLE public.validation_seed ADD CONSTRAINT immediate_check CHECK (public.seed_check(id));
CREATE TABLE public.validated_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA inline_items;
SET search_path TO inline_items, public;
CREATE FUNCTION public.inline_check(integer) RETURNS boolean LANGUAGE sql
AS 'CREATE DOMAIN inline_items.item_id AS integer; SELECT true';
ALTER TABLE public.validation_seed ADD COLUMN checked_id integer CHECK (public.inline_check(checked_id));
CREATE TABLE public.inline_check_cast (CHECK (NULL::item_id IS NULL));

CREATE TABLE public.review_rows (id integer);
INSERT INTO public.review_rows VALUES (1);
CREATE SCHEMA review_items;
SET search_path TO review_items, public;
CREATE FUNCTION public.review_id(integer) RETURNS boolean LANGUAGE sql
AS 'CREATE DOMAIN review_items.item_id AS integer; SELECT true';
ALTER TABLE public.review_rows ADD CONSTRAINT review_check CHECK (public.review_id(id)) NOT VALID;
ALTER TABLE public.review_rows ADD CONSTRAINT positive_check CHECK (id > 0) NOT VALID;
ALTER TABLE public.review_rows VALIDATE CONSTRAINT positive_check;
CREATE TABLE public.before_review_cast (CHECK (NULL::item_id IS NULL));
ALTER TABLE public.review_rows VALIDATE CONSTRAINT review_check;
CREATE TABLE public.after_review_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA repeat_items;
SET search_path TO repeat_items, public;
ALTER TABLE public.review_rows VALIDATE CONSTRAINT review_check;
CREATE TABLE public.repeat_review_cast (CHECK (NULL::item_id IS NULL));

CREATE SCHEMA domain_check_items;
CREATE FUNCTION public.install_domain_check_type(integer) RETURNS boolean LANGUAGE sql
AS 'CREATE DOMAIN domain_check_items.item_id AS integer; SELECT true';
CREATE DOMAIN public.check_probe AS integer CHECK (public.install_domain_check_type(value));
SET search_path TO domain_check_items, public;
SELECT * FROM unnest(ARRAY[1::public.check_probe], ARRAY[2]);
CREATE TABLE public.domain_check_unnest_cast (CHECK (NULL::item_id IS NULL));
