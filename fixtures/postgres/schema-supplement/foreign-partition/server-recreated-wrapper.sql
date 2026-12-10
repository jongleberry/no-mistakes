CREATE FOREIGN DATA WRAPPER old_archive_fdw;
CREATE FOREIGN DATA WRAPPER new_archive_fdw;
CREATE SERVER archive_server FOREIGN DATA WRAPPER old_archive_fdw;

DO $migration$
BEGIN
  IF current_setting('app.clean_archives', true) = 'yes' THEN
    DROP SERVER IF EXISTS archive_server CASCADE;
  END IF;
END
$migration$;

CREATE SERVER IF NOT EXISTS archive_server FOREIGN DATA WRAPPER new_archive_fdw;
CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive_server;

DROP FOREIGN DATA WRAPPER old_archive_fdw CASCADE;
