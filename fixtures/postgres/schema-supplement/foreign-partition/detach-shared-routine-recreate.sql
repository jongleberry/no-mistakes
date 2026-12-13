CREATE TABLE public.events (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.events_archive PARTITION OF public.events FOR VALUES FROM (0) TO (100);

CREATE FUNCTION public.total() RETURNS bigint LANGUAGE sql
BEGIN ATOMIC
  SELECT count(*) FROM public.events
  UNION ALL
  SELECT count(*) FROM public.events_archive;
END;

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

CREATE FUNCTION public.total() RETURNS bigint LANGUAGE sql
BEGIN ATOMIC
  SELECT 42::bigint;
END;
