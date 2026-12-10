DO $migration$
BEGIN
  IF current_setting('app.create_partition', true) = 'on' THEN
    CREATE TABLE public.events_quarter PARTITION OF archive_store.events
      FOR VALUES FROM (0) TO (100) PARTITION BY RANGE (id);
    CREATE TABLE public.events_rollup PARTITION OF archive_store.events
      FOR VALUES FROM (100) TO (200) PARTITION BY RANGE (id);
  ELSE
    CREATE TABLE public.events_rollup PARTITION OF archive_store.events FOR VALUES FROM (100) TO (200);
  END IF;
END
$migration$;
