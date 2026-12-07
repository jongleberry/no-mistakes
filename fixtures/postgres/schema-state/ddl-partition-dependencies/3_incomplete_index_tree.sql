CREATE TABLE events (id integer, region integer) PARTITION BY LIST (region);
CREATE TABLE region_events PARTITION OF events FOR VALUES IN (0) PARTITION BY RANGE (id);
CREATE TABLE local_events PARTITION OF region_events FOR VALUES FROM (0) TO (100);
CREATE INDEX events_id ON ONLY events (id);
CREATE INDEX region_events_id ON ONLY region_events (id);
ALTER INDEX events_id ATTACH PARTITION region_events_id;
