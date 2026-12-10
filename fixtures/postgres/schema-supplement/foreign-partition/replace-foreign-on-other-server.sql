CREATE SERVER alternate_server FOREIGN DATA WRAPPER new_archive_fdw;
DO $migration$
BEGIN
  IF current_setting('app.clean_archives', true) = 'yes' THEN
    NULL;
    DROP FOREIGN TABLE events_archive;
  END IF;
END
$migration$;

CREATE FOREIGN TABLE IF NOT EXISTS events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER alternate_server;
DROP SERVER archive_server CASCADE;
