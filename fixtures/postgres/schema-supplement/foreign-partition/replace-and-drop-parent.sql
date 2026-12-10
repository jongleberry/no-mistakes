DROP TABLE events;
CREATE TABLE IF NOT EXISTS events_archive (id integer) PARTITION BY RANGE (id);
CREATE TABLE events_archive_default PARTITION OF events_archive DEFAULT;
CREATE TABLE events_archive_range PARTITION OF events_archive
  FOR VALUES FROM (MINVALUE) TO (100);
