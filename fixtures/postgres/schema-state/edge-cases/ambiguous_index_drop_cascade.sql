CREATE SCHEMA staging;
CREATE TABLE staging.readers (id integer);
CREATE TABLE public.readers (id integer);
CREATE UNIQUE INDEX readers_id_uidx ON staging.readers (id);
CREATE UNIQUE INDEX readers_id_uidx ON public.readers (id);
CREATE TABLE public.subscriptions (reader_id integer REFERENCES public.readers (id));
SET search_path = staging, public;

DO $$ BEGIN
  IF current_setting('migration.drop_staging_index', true) = 'on' THEN
    DROP INDEX staging.readers_id_uidx;
  END IF;
END $$;

DROP INDEX IF EXISTS readers_id_uidx CASCADE;
