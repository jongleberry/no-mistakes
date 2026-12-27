CREATE TABLE events (id bigint, created_at date) PARTITION BY RANGE (id);
CREATE TABLE recent PARTITION OF events FOR VALUES FROM (1) TO (100);
CREATE INDEX recent_id ON recent (id);
CREATE INDEX events_id ON events (id);
CREATE INDEX recent_wide ON recent (id, created_at);
