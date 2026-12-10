CREATE TABLE public.events (id integer) PARTITION BY RANGE (id);

DO $migration$
BEGIN
  IF current_setting('app.local_archive', true) = 'on' THEN
    CREATE TABLE public.events_archive PARTITION OF public.events FOR VALUES FROM (0) TO (100);
  ELSE
    CREATE TABLE public.events_archive PARTITION OF archive_store.events FOR VALUES FROM (0) TO (100);
  END IF;

  IF current_setting('app.local_archive', true) IS DISTINCT FROM 'on' THEN
    CREATE TABLE public.other_archive PARTITION OF archive_store.events FOR VALUES FROM (100) TO (200);
  END IF;
END
$migration$;
