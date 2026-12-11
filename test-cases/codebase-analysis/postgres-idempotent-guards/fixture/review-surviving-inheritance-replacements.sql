CREATE EXTENSION postgres_fdw;
CREATE SCHEMA staging;
CREATE SCHEMA migration_role;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE migration_role.role_parent (id integer);
CREATE TABLE staging.role_parent (id integer);
CREATE TABLE public.role_parent (id integer);
CREATE TABLE staging.rename_parent (id integer);
CREATE TABLE staging.detach_parent (id integer);
CREATE FOREIGN TABLE public.role_events (id integer) SERVER archive_server;
CREATE FOREIGN TABLE public.renamed_events (id integer) SERVER archive_server;
CREATE FOREIGN TABLE public.retired_events (id integer) SERVER archive_server;
CREATE FOREIGN TABLE public.detached_events (id integer) SERVER archive_server;

DO $migration$
BEGIN
  IF current_setting('app.drop_foreign', true) = 'on' THEN
    DROP FOREIGN TABLE public.role_events, public.renamed_events, public.retired_events, public.detached_events;
  END IF;
END
$migration$;

SET search_path TO "$user", staging, public;
CREATE TABLE IF NOT EXISTS public.role_events () INHERITS (role_parent);
CREATE TABLE IF NOT EXISTS public.renamed_events () INHERITS (staging.rename_parent);
CREATE TABLE IF NOT EXISTS public.retired_events () INHERITS (staging.rename_parent);
CREATE TABLE IF NOT EXISTS public.detached_events () INHERITS (staging.detach_parent);
DROP SERVER archive_server CASCADE;

DO $migration$
BEGIN
  IF current_setting('app.rename_parent', true) = 'on' THEN
    ALTER TABLE staging.rename_parent RENAME TO retained_parent;
  END IF;
END
$migration$;
ALTER TABLE IF EXISTS public.detached_events NO INHERIT staging.detach_parent;
DROP TABLE IF EXISTS staging.role_parent, public.role_parent CASCADE;
DROP TABLE IF EXISTS staging.rename_parent, staging.detach_parent CASCADE;
CREATE TABLE IF NOT EXISTS public.role_events (id integer PRIMARY KEY);
CREATE TABLE IF NOT EXISTS public.renamed_events (id integer PRIMARY KEY);
CREATE TABLE IF NOT EXISTS public.detached_events (id integer PRIMARY KEY);

DROP TABLE IF EXISTS staging.retained_parent CASCADE;
CREATE TABLE IF NOT EXISTS public.retired_events (fresh_id integer PRIMARY KEY);
