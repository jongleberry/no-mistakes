CREATE TABLE events (id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;
