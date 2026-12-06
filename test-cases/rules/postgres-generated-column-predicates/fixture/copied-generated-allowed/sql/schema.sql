CREATE TABLE events (
    id uuid PRIMARY KEY
);
-- no-mistakes-unanalyzable: copied columns checked manually
CREATE TABLE archived_events (LIKE events INCLUDING ALL);
