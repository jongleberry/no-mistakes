CREATE INDEX Idx_Events_Topic ON events (topic_id);
CREATE INDEX events_topic_time_idx ON events (topic_id, created_at);
CREATE INDEX "Idx_Events_Quoted" ON events (category_id);
CREATE INDEX events_category_time_idx ON events (category_id, created_at);
CREATE INDEX "Idx_Events_Uncovered" ON events (owner_id);
CREATE INDEX events_owner_time_idx ON events (owner_id, created_at);
