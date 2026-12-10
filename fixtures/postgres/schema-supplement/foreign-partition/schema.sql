CREATE TABLE events (id integer, bucket_id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE TABLE events_default PARTITION OF events DEFAULT;
CREATE FOREIGN TABLE events_archive PARTITION OF events
  FOR VALUES FROM (MINVALUE) TO (100) SERVER archive;

CREATE TABLE ranged_events (id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE TABLE ranged_events_first PARTITION OF ranged_events
  FOR VALUES FROM (MINVALUE) TO (100);

CREATE TABLE live_events (id integer, account_id uuid) PARTITION BY RANGE (id);
CREATE TABLE live_events_default PARTITION OF live_events DEFAULT;
CREATE FOREIGN TABLE live_events_archive (id integer, account_id uuid) SERVER archive;
ALTER TABLE live_events ATTACH PARTITION live_events_archive
  FOR VALUES FROM (MINVALUE) TO (100);
DROP FOREIGN TABLE live_events_archive;
