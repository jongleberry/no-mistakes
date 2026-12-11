CREATE EXTENSION postgres_fdw;
CREATE SERVER retained FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER removed FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER conditional FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER guarded_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER cleanup_server FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER retained;

CREATE TABLE retired (id integer) PARTITION BY RANGE (id);
CREATE TABLE retired_default PARTITION OF retired DEFAULT;
CREATE FOREIGN TABLE retired_archive PARTITION OF retired
  FOR VALUES FROM (MINVALUE) TO (100) SERVER removed;

CREATE TABLE uncertain (id integer) PARTITION BY RANGE (id);
CREATE TABLE uncertain_default PARTITION OF uncertain DEFAULT;
CREATE FOREIGN TABLE uncertain_archive PARTITION OF uncertain
  FOR VALUES FROM (MINVALUE) TO (100) SERVER conditional;

CREATE TABLE cleanup_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE cleanup_default PARTITION OF cleanup_events DEFAULT;
CREATE FOREIGN TABLE cleanup_archive PARTITION OF cleanup_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER cleanup_server;

CREATE TABLE guarded_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE guarded_default PARTITION OF guarded_events DEFAULT;
CREATE FOREIGN TABLE guarded_archive PARTITION OF guarded_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER guarded_server;

DO $migration$
BEGIN
  <<return>> BEGIN
    EXIT "return";
    DROP SERVER retained CASCADE;
    RETURN;
  END return;
  <<batch>> FOR iteration IN 1..1 LOOP
    BEGIN
      CONTINUE batch;
      DROP SERVER retained CASCADE;
    END;
  END LOOP batch;
  DROP SERVER removed CASCADE;
  <<guarded>> BEGIN
    IF current_setting('app.keep_archive', true) = 'yes' THEN
      EXIT guarded;
    END IF;
    DROP SERVER guarded_server CASCADE;
  END guarded;
  <<decision>> BEGIN
    EXIT decision WHEN current_setting('app.keep_archive', true) = 'yes';
    DROP SERVER conditional CASCADE;
  END decision;
  <<cleanup>> BEGIN
    <<guard>> BEGIN
      EXIT cleanup WHEN current_setting('app.skip_cleanup', true) = 'yes';
      EXIT guard WHEN true;
      EXIT cleanup;
    END guard;
    DROP SERVER cleanup_server CASCADE;
  END cleanup;
END
$migration$;
