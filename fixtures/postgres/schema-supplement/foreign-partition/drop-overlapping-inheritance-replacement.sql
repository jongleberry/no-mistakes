CREATE FOREIGN DATA WRAPPER archive_fdw;
CREATE SERVER archive_server FOREIGN DATA WRAPPER archive_fdw;
CREATE TABLE archive_parent (id integer);
CREATE TABLE archive_child () INHERITS (archive_parent);
CREATE FOREIGN TABLE events_archive (id integer) SERVER archive_server;

DO $migration$
BEGIN
  IF current_setting('app.clean_archives', true) = 'yes' THEN
    DROP FOREIGN TABLE events_archive;
  END IF;
END
$migration$;

CREATE TABLE IF NOT EXISTS events_archive () INHERITS (archive_parent);
DROP SERVER archive_server CASCADE;
ALTER TABLE IF EXISTS events_archive INHERIT archive_child;
DROP TABLE archive_parent CASCADE;
