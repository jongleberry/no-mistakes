CREATE TABLE events (
    id uuid PRIMARY KEY,
    created_at timestamp GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED
);
CREATE TABLE archived_events (LIKE events INCLUDING ALL);
