CREATE EXTENSION postgres_fdw;
CREATE SCHEMA staging;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE public.exact_parent (id integer);
CREATE TABLE staging.shadow_parent (id integer);
CREATE TABLE public.shadow_parent (id integer);
CREATE FOREIGN TABLE public.events (id integer) SERVER archive_server;
CREATE FOREIGN TABLE public.fallback_events (id integer) SERVER archive_server;

DO $migration$
BEGIN
  IF current_setting('app.drop_foreign', true) = 'on' THEN
    DROP FOREIGN TABLE public.events, public.fallback_events;
  ELSE
    DROP TABLE public.exact_parent, staging.shadow_parent;
  END IF;
END
$migration$;

SET search_path TO staging, public;
CREATE TABLE IF NOT EXISTS public.events () INHERITS (public.exact_parent);
CREATE TABLE IF NOT EXISTS public.fallback_events () INHERITS (shadow_parent);
DROP SERVER archive_server CASCADE;
DROP TABLE IF EXISTS public.exact_parent CASCADE;
DROP TABLE IF EXISTS staging.shadow_parent CASCADE;
CREATE TABLE IF NOT EXISTS public.events (replacement_id integer PRIMARY KEY);
