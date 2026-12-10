CREATE EXTENSION postgres_fdw;
CREATE SERVER archive_server FOREIGN DATA WRAPPER postgres_fdw;
CREATE SERVER other_server FOREIGN DATA WRAPPER postgres_fdw;

CREATE TABLE events (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive_server;
CREATE FOREIGN TABLE events_older PARTITION OF events
  FOR VALUES FROM (100) TO (200) SERVER archive_server;
CREATE FOREIGN TABLE events_recent PARTITION OF events
  FOR VALUES FROM (200) TO (300) SERVER other_server;
CREATE VIEW archived_events AS
  SELECT id FROM events_archive UNION ALL SELECT id FROM events_older;

DROP SERVER archive_server CASCADE;
