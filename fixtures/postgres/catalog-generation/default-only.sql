CREATE SCHEMA partition_demo;
SET search_path TO partition_demo;

CREATE TABLE audit_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE audit_events_default PARTITION OF audit_events DEFAULT;

CREATE TABLE mixed_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE mixed_events_default PARTITION OF mixed_events DEFAULT;
CREATE TABLE mixed_events_early PARTITION OF mixed_events FOR VALUES FROM (0) TO (100);

CREATE TABLE empty_events (id integer) PARTITION BY RANGE (id);

CREATE SCHEMA partition_details;
CREATE TABLE nested_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE partition_details.nested_events_default
  PARTITION OF nested_events DEFAULT PARTITION BY RANGE (id);
CREATE TABLE partition_details.nested_events_low
  PARTITION OF partition_details.nested_events_default FOR VALUES FROM (MINVALUE) TO (100);
CREATE TABLE partition_details.nested_events_high
  PARTITION OF partition_details.nested_events_default FOR VALUES FROM (100) TO (MAXVALUE);
