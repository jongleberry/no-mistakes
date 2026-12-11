CREATE EXTENSION postgres_fdw;
CREATE SERVER loop_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER commit_server FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE loop_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE loop_default PARTITION OF loop_events DEFAULT;
CREATE FOREIGN TABLE loop_range PARTITION OF loop_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER loop_server;

CREATE TABLE commit_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE commit_default PARTITION OF commit_events DEFAULT;
CREATE FOREIGN TABLE commit_range PARTITION OF commit_events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER commit_server;

DO $$
BEGIN
  DROP SERVER loop_server CASCADE;
  LOOP
    EXIT;
  END LOOP;
  ROLLBACK;
END;
$$;

DO $$
BEGIN
  CREATE TABLE commit_candidate (id integer);
  IF current_setting('app.commit_early', true) = 'yes' THEN
    COMMIT;
  END IF;
  DROP SERVER commit_server CASCADE;
  ROLLBACK;
END;
$$;
