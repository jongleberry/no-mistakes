CREATE EXTENSION postgres_fdw;
CREATE SCHEMA archive;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER shadow_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE public.readers (id integer PRIMARY KEY);
SET search_path TO public;
CREATE TABLE public.rename_parent (id integer);
CREATE TABLE public.attach_parent (id integer);
CREATE TABLE public.shadow_parent (id integer);
CREATE TABLE archive.shadow_parent (id integer PRIMARY KEY);
CREATE FOREIGN TABLE public.rename_events (id integer) SERVER archive_server;
CREATE FOREIGN TABLE public.attach_events (id integer) SERVER archive_server;
CREATE FOREIGN TABLE public.shadow_events (id integer) SERVER shadow_server;

DO $migration$
BEGIN
  IF current_setting('app.drop_foreign', true) = 'on' THEN
    DROP FOREIGN TABLE public.rename_events, public.attach_events;
  END IF;
END
$migration$;

CREATE TABLE IF NOT EXISTS public.rename_events () INHERITS (public.rename_parent);
CREATE TABLE IF NOT EXISTS public.attach_events () INHERITS (public.attach_parent);
DROP SERVER archive_server CASCADE;

ALTER TABLE IF EXISTS rename_events RENAME TO archived_events;
CREATE TABLE IF NOT EXISTS public.rename_events (fresh_id integer PRIMARY KEY);
ALTER TABLE IF EXISTS public.attach_events NO INHERIT public.attach_parent;
ALTER TABLE IF EXISTS public.attach_events INHERIT public.attach_parent;
DROP TABLE public.attach_parent CASCADE;
CREATE TABLE IF NOT EXISTS public.attach_events (fresh_id integer PRIMARY KEY);

DO $migration$
BEGIN
  IF current_setting('app.temp_parent', true) = 'on' THEN
    EXECUTE 'CREATE TEMP TABLE shadow_parent (id integer)';
  ELSE
    DROP FOREIGN TABLE public.shadow_events;
  END IF;
END
$migration$;
CREATE TABLE IF NOT EXISTS public.shadow_events () INHERITS (shadow_parent);
DROP SERVER shadow_server CASCADE;

CREATE SERVER parent_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER child_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE archive.fallback_parent (id integer PRIMARY KEY);
CREATE FOREIGN TABLE public.fallback_parent (id integer) SERVER parent_server;
CREATE FOREIGN TABLE public.fallback_events (id integer) SERVER child_server;
SET search_path TO public, archive;

DO $migration$
BEGIN
  IF current_setting('app.temp_parent', true) = 'on' THEN
    EXECUTE 'CREATE TEMP TABLE fallback_parent (id integer)';
  ELSE
    DROP FOREIGN TABLE public.fallback_parent, public.fallback_events;
  END IF;
END
$migration$;
CREATE TABLE IF NOT EXISTS public.fallback_events () INHERITS (fallback_parent);
DROP SERVER child_server CASCADE;
DROP SERVER parent_server CASCADE;

CREATE TABLE archive.readers (id integer PRIMARY KEY);
CREATE TABLE archive.retired (id integer);
DROP TABLE archive.retired;
DROP TABLE IF EXISTS archive.retired CASCADE;
