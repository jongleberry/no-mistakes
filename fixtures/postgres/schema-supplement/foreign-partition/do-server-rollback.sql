CREATE EXTENSION postgres_fdw;

CREATE SERVER retained FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER removed FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER retained;

CREATE TABLE retired (id integer) PARTITION BY RANGE (id);
CREATE TABLE retired_default PARTITION OF retired DEFAULT;
CREATE FOREIGN TABLE retired_archive PARTITION OF retired
  FOR VALUES FROM (MINVALUE) TO (100) SERVER removed;

DO $migration$
BEGIN
  <<perform>> BEGIN
    NULL;
    DROP SERVER retained CASCADE;
    RAISE EXCEPTION 'rollback nested changes';
  EXCEPTION
    WHEN raise_exception THEN NULL;
  END perform;
  <<return>> BEGIN
    DROP SERVER removed CASCADE;
  END return;
  PERFORM 1 AS exception;
END
$migration$;
