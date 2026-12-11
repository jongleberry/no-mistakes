CREATE SCHEMA partition_details;
CREATE TABLE events (id integer NOT NULL) PARTITION BY RANGE (id);
CREATE TABLE partition_details.events_default PARTITION OF events DEFAULT PARTITION BY RANGE (id);
CREATE TABLE partition_details.events_low PARTITION OF partition_details.events_default
  FOR VALUES FROM (MINVALUE) TO (100);
CREATE TABLE partition_details.events_high PARTITION OF partition_details.events_default
  FOR VALUES FROM (100) TO (MAXVALUE);
