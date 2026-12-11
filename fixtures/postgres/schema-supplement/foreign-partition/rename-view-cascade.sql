CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_archive PARTITION OF events DEFAULT;
CREATE VIEW archive_report AS SELECT id FROM events_archive;

DO $migration$
BEGIN
  ALTER TABLE events_archive RENAME TO retired_archive;
  IF current_setting('app.rollback_rename', true) = 'yes' THEN
    RAISE EXCEPTION 'restore the original partition';
  END IF;
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

DROP TABLE IF EXISTS retired_archive CASCADE;
