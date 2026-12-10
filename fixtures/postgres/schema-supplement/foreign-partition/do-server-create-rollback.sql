CREATE EXTENSION postgres_fdw;

CREATE FOREIGN DATA WRAPPER stale_fdw;
DO $migration$
BEGIN
  BEGIN
    NULL;
    CREATE SERVER recycled FOREIGN DATA WRAPPER stale_fdw;
    RAISE EXCEPTION 'rollback server creation';
  EXCEPTION
    WHEN raise_exception THEN NULL;
  END;
  RAISE EXCEPTION 'rollback outer block';
EXCEPTION
  WHEN raise_exception THEN NULL;
END
$migration$;

CREATE SERVER IF NOT EXISTS recycled FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE recycled_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE recycled_default PARTITION OF recycled_events DEFAULT;
CREATE FOREIGN TABLE recycled_archive PARTITION OF recycled_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER recycled;
DROP FOREIGN DATA WRAPPER stale_fdw CASCADE;
