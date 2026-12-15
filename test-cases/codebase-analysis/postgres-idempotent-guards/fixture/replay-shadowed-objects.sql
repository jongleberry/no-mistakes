CREATE TYPE migrator.status AS ENUM ('other');
CREATE FUNCTION migrator.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE TYPE public.status AS ENUM ('active');
CREATE FUNCTION public.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 42 $$;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE public.remote_items (id integer) SERVER archive_server;
CREATE VIEW public.from_type AS SELECT 'active'::public.status AS id;
CREATE VIEW public.from_function AS SELECT public.answer() AS id;
CREATE VIEW public.from_server AS SELECT id FROM public.remote_items;
DO $$ BEGIN
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.from_type RENAME TO type_moved';
    EXECUTE 'ALTER VIEW public.from_function RENAME TO function_moved';
    EXECUTE 'ALTER VIEW public.from_server RENAME TO server_moved';
  END IF;
END $$;
SET search_path TO "$user", public;
DROP TYPE status CASCADE;
DROP FUNCTION answer() CASCADE;
DROP SERVER archive_server CASCADE;
CREATE TABLE IF NOT EXISTS public.type_moved (id integer);
CREATE TABLE IF NOT EXISTS public.function_moved (id integer);
CREATE TABLE IF NOT EXISTS public.server_moved (id integer);
