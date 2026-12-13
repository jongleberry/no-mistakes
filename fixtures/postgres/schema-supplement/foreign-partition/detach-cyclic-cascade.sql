CREATE SCHEMA shadow;
SET search_path TO shadow, public;

CREATE TABLE shadow.report (id integer);
CREATE FUNCTION public.f(x report) RETURNS integer LANGUAGE sql AS $$
  SELECT x.id
$$;

CREATE TABLE public.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.events_archive PARTITION OF public.events FOR VALUES FROM (0) TO (100);
CREATE VIEW public.archive_report AS
  SELECT id, public.f(NULL::shadow.report) AS tag FROM public.events_archive;
CREATE DOMAIN public.archive_view_row AS public.archive_report;
CREATE TABLE public.holder (payload public.archive_view_row);
CREATE VIEW public.report AS SELECT payload FROM public.holder;

DO $migration$
BEGIN
  ALTER TABLE public.events DETACH PARTITION public.events_archive;
  IF current_setting('app.rollback_detach', true) = 'yes' THEN
    RAISE EXCEPTION 'restore partition attachment';
  END IF;
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

DROP TABLE public.events CASCADE;
