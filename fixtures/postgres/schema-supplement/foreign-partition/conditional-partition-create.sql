CREATE TABLE events (id integer) PARTITION BY RANGE (id);

DO $migration$
BEGIN
  IF current_setting('app.create_partition', true) = 'on' THEN
    CREATE TABLE events_archive PARTITION OF events FOR VALUES FROM (0) TO (100);
  END IF;
END
$migration$;
