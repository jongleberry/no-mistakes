CREATE SCHEMA partition_demo;
SET search_path TO partition_demo;

CREATE TABLE audit_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE audit_events_default PARTITION OF audit_events DEFAULT;

CREATE TABLE mixed_events (id integer) PARTITION BY RANGE (id);
CREATE TABLE mixed_events_default PARTITION OF mixed_events DEFAULT;
CREATE TABLE mixed_events_early PARTITION OF mixed_events FOR VALUES FROM (0) TO (100);

CREATE TABLE empty_events (id integer) PARTITION BY RANGE (id);
