DO $migration$
BEGIN
  IF current_setting('app.create_partition', true) = 'on' THEN
    CREATE TABLE public.catalog_archive PARTITION OF public.catalog_events FOR VALUES FROM (0) TO (100);
  END IF;
END
$migration$;

ALTER TABLE public.catalog_events RENAME TO old_catalog_events;
CREATE TABLE public.catalog_events (id integer) PARTITION BY RANGE (id);
