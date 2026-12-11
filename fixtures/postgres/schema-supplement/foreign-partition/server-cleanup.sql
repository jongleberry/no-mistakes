CREATE EXTENSION postgres_fdw;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER renamed_server FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive_server;
CREATE VIEW archived_events AS SELECT id FROM events_archive;

CREATE TABLE renamed_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE renamed_default PARTITION OF renamed_events DEFAULT;
CREATE FOREIGN TABLE renamed_archive PARTITION OF renamed_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER renamed_server;

DO $migration$
BEGIN
  IF current_setting('app.clean_archives', true) = 'yes' THEN
    DROP SERVER IF EXISTS archive_server CASCADE;
    ALTER SERVER renamed_server RENAME TO alternate_server;
  END IF;
END
$migration$;

DROP SERVER IF EXISTS archive_server CASCADE;
DROP SERVER IF EXISTS renamed_server CASCADE;
