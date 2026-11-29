CREATE TABLE events (topic_id int, created_at timestamptz);
CREATE INDEX events_topic_desc ON events (topic_id DESC);
CREATE INDEX events_topic_desc_nulls_last ON events (topic_id DESC NULLS LAST);
CREATE INDEX events_topic_created ON events (topic_id, created_at);

CREATE TABLE messages (channel_id int, sequence_id bigint, created_at timestamptz);
CREATE INDEX messages_mixed_order ON messages (channel_id DESC, sequence_id);
CREATE INDEX messages_channel_sequence_created ON messages (channel_id, sequence_id, created_at);
