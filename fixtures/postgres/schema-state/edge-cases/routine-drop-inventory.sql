CREATE TABLE public.items (id integer);
DROP ROUTINE IF EXISTS public.old_value() RESTRICT;
DROP ROUTINE IF EXISTS public.old_version();
DROP ROUTINE IF EXISTS public.old_check() CASCADE;
DROP OWNED BY legacy_owner;
CREATE SCHEMA IF NOT EXISTS existing_app;
BEGIN;
CREATE SCHEMA rolled_back;
ROLLBACK;
CREATE TABLE public.retired (id integer);
CREATE UNIQUE INDEX retired_expression ON public.retired ((id + 1));
ALTER INDEX public.retired_expression ALTER COLUMN 1 SET STATISTICS -1;
CREATE SCHEMA "NewApp";
DROP ROUTINE IF EXISTS "NewApp".new_value() RESTRICT;
DROP TABLE public.retired;
CREATE SCHEMA moved_into;
CREATE FUNCTION public.surviving() RETURNS integer LANGUAGE sql RETURN 1;
ALTER FUNCTION public.surviving() SET SCHEMA moved_into;
CREATE SCHEMA renamed_into;
ALTER SCHEMA renamed_into RENAME TO empty_app;
ALTER SCHEMA existing_app RENAME TO renamed_into;
CREATE FUNCTION "NewApp".local_version() RETURNS integer LANGUAGE sql RETURN 1;
ALTER FUNCTION "NewApp".local_version() SET SCHEMA "NewApp";
ALTER FUNCTION "NewApp".local_version() RENAME TO current_version;
ALTER SCHEMA "NewApp" OWNER TO app_owner;
DO $$
BEGIN
  IF current_setting('app.create_schema', true) = 'on' THEN
    CREATE SCHEMA conditional_app;
  END IF;
END
$$;
DROP ROUTINE IF EXISTS "Archive".old_version(integer), archive.other_version() RESTRICT;
DROP ROUTINE IF EXISTS "Archive".old_version(integer), other_version();
