CREATE SERVER archive FOREIGN DATA WRAPPER postgres_fdw;
CREATE TABLE events (id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;

CREATE PROCEDURE unused_retire_archive()
LANGUAGE SQL
BEGIN ATOMIC
  SELECT 1;
  DROP SERVER archive CASCADE;
END;

CREATE SERVER retired_archive FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE retired_events_archive PARTITION OF events
  FOR VALUES FROM (100) TO (200) SERVER retired_archive;
DROP SERVER retired_archive CASCADE;
