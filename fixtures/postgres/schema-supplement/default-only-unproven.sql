CREATE TABLE events (created_at timestamptz NOT NULL) PARTITION BY RANGE (created_at);
CREATE TABLE other_child (id bigint);
ALTER TABLE IF EXISTS missing_parent ATTACH PARTITION other_child FOR VALUES FROM (1) TO (2);
