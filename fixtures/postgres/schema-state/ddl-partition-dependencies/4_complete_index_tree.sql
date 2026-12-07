CREATE INDEX local_events_id ON local_events (id);
ALTER INDEX region_events_id ATTACH PARTITION local_events_id;
