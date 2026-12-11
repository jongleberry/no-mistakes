CREATE TABLE legacy_archive (id integer);
CREATE TABLE archive () INHERITS (legacy_archive);
CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;

DO $migration$
BEGIN
  BEGIN
    DROP TABLE legacy_archive CASCADE;
    IF current_setting('app.keep_archive', true) = 'yes' THEN
      RAISE EXCEPTION 'keep the old archive';
    END IF;
  EXCEPTION
    WHEN raise_exception THEN NULL;
  END;
END
$migration$;

CREATE TABLE IF NOT EXISTS archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100);
