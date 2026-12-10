CREATE EXTENSION postgres_fdw;
CREATE FOREIGN DATA WRAPPER removable_fdw;
CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER removable FOREIGN DATA WRAPPER removable_fdw;
CREATE SERVER other FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER conditional FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;

CREATE TABLE retired (id integer) PARTITION BY RANGE (id);
CREATE TABLE retired_default PARTITION OF retired DEFAULT;
CREATE FOREIGN TABLE retired_remote PARTITION OF retired
  FOR VALUES FROM (MINVALUE) TO (100) SERVER removable;
CREATE FOREIGN TABLE retired_other PARTITION OF retired
  FOR VALUES FROM (100) TO (200) SERVER other;

CREATE TABLE uncertain (id integer) PARTITION BY RANGE (id);
CREATE TABLE uncertain_default PARTITION OF uncertain DEFAULT;
CREATE FOREIGN TABLE uncertain_remote PARTITION OF uncertain
  FOR VALUES FROM (MINVALUE) TO (100) SERVER conditional;

DO $migration$
BEGIN
  ALTER SERVER archive RENAME TO renamed_archive;
  ALTER FOREIGN DATA WRAPPER removable_fdw RENAME TO renamed_fdw;
  DROP FOREIGN DATA WRAPPER renamed_fdw CASCADE;
  DROP SERVER other CASCADE;
END
$migration$;
DROP SERVER IF EXISTS archive CASCADE;

DO $migration$
BEGIN
  IF current_setting('app.drop_archive', true) = 'yes' THEN
    DROP SERVER conditional CASCADE;
  END IF;
  RETURN;
  DROP SERVER renamed_archive CASCADE;
END
$migration$;
