CREATE TABLE old_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE old_events_default PARTITION OF old_events DEFAULT;
CREATE TABLE archive PARTITION OF old_events FOR VALUES FROM (MINVALUE) TO (100);
CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;

DO $migration$
BEGIN
  IF current_setting('app.detach_archive', true) = 'yes' THEN
    NULL;
    ALTER TABLE old_events DETACH PARTITION archive;
  END IF;
END
$migration$;

CREATE TABLE IF NOT EXISTS archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100);
