CREATE SCHEMA staging;
CREATE TABLE public.accounts (id integer PRIMARY KEY);
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.events_default PARTITION OF public.events DEFAULT;
CREATE TABLE public.events_january PARTITION OF public.events FOR VALUES FROM (0) TO (100);

DO $migration$
BEGIN
  IF current_setting('app.shadow', true) = 'yes' THEN
    CREATE TABLE staging.readers (id integer PRIMARY KEY);
  END IF;
  IF current_setting('app.rename', true) = 'yes' THEN
    ALTER TABLE public.events_default RENAME TO events_archive;
    ALTER TABLE public.events_january RENAME TO january_archive;
  END IF;
END
$migration$;

SET search_path TO staging, public;
CREATE TABLE IF NOT EXISTS public.events_default () INHERITS (public.accounts);
CREATE TABLE IF NOT EXISTS public.events_january () INHERITS (readers);
