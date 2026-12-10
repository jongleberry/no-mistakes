CREATE SCHEMA staging;
CREATE TABLE staging.events (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE public.events_jan PARTITION OF staging.events FOR VALUES FROM (1) TO (100);
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF current_setting('migration.drop_events', true) = 'on' THEN
    DROP TABLE staging.events;
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.events_jan (id integer);
