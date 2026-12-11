CREATE SCHEMA staging;
CREATE TABLE staging.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TABLE public.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.events_january (id integer);
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $migration$
BEGIN
  IF current_setting('app.partition', true) = 'yes' THEN
    CREATE TABLE staging.items PARTITION OF staging.events DEFAULT;
    ALTER TABLE public.events ATTACH PARTITION public.events_january
      FOR VALUES FROM (0) TO (100);
  END IF;
END
$migration$;

SET search_path TO staging, public;
ALTER TABLE items DROP CONSTRAINT IF EXISTS items_pkey;
