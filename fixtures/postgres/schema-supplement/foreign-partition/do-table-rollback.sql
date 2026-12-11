CREATE TABLE dropped_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE dropped_default PARTITION OF dropped_events DEFAULT;
CREATE TABLE dropped_events_archive PARTITION OF dropped_events
  FOR VALUES FROM (MINVALUE) TO (100);

CREATE TABLE detached_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE detached_default PARTITION OF detached_events DEFAULT;
CREATE TABLE detached_events_archive PARTITION OF detached_events
  FOR VALUES FROM (MINVALUE) TO (100);

DO $migration$
BEGIN
  BEGIN
    DROP TABLE dropped_events_archive;
    ALTER TABLE detached_events DETACH PARTITION detached_events_archive;
    RAISE EXCEPTION 'roll back the partition changes';
  EXCEPTION
    WHEN raise_exception THEN NULL;
  END;
END
$migration$;

CREATE TABLE created_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE attached_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE attached_events_default (id integer);

DO $migration$
BEGIN
  CREATE TABLE created_events_child PARTITION OF created_events DEFAULT;
  ALTER TABLE attached_events ATTACH PARTITION attached_events_default DEFAULT;
  RAISE EXCEPTION 'rollback the partition additions';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

CREATE TABLE IF NOT EXISTS created_events_child PARTITION OF created_events
  FOR VALUES FROM (MINVALUE) TO (100);
