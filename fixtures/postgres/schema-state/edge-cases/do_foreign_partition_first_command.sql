CREATE EXTENSION postgres_fdw;
CREATE SERVER remote_srv FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE events (id integer) PARTITION BY RANGE (id);

DO $$
BEGIN
  CREATE FOREIGN TABLE events_old PARTITION OF events
    FOR VALUES FROM (0) TO (100) SERVER remote_srv;
END;
$$;

DO $$
BEGIN
  ALTER FOREIGN TABLE events_old RENAME TO events_archive;
END;
$$;
