CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_archive PARTITION OF events FOR VALUES FROM (0) TO (100);
CREATE VIEW archive_report AS SELECT id FROM events_archive;
CREATE DOMAIN archive_row AS events_archive;
CREATE VIEW domain_report AS SELECT NULL::archive_row AS payload;
CREATE FUNCTION read_archive(row events_archive) RETURNS integer LANGUAGE sql AS $$
  SELECT row.id
$$;

DO $migration$
BEGIN
  ALTER TABLE events DETACH PARTITION events_archive;
  IF current_setting('app.rollback_detach', true) = 'yes' THEN
    RAISE EXCEPTION 'restore partition attachment';
  END IF;
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

DROP TABLE events CASCADE;
