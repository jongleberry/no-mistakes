CREATE EXTENSION postgres_fdw;
DO $migration$
BEGIN
  NULL;
  CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;
  RAISE EXCEPTION 'rollback server creation';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;
DO $migration$
BEGIN
  IF current_setting('app.ensure_archive', true) = 'yes' THEN
    CREATE SERVER IF NOT EXISTS archive FOREIGN DATA WRAPPER postgres_fdw;
  END IF;
END
$migration$;
CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;
DROP SERVER archive CASCADE;
