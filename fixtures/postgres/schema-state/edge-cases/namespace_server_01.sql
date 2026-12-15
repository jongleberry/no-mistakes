CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE events_archive (id int) SERVER archive_server;
CREATE TABLE reports (id int);
DO $$ BEGIN
  IF current_setting('migration.drop_archive', true) = 'on' THEN
    EXECUTE 'DROP FOREIGN TABLE events_archive';
  END IF;
END $$;
CREATE TABLE IF NOT EXISTS events_archive (id int, CONSTRAINT report_idx UNIQUE (id));
DROP SERVER archive_server CASCADE;
