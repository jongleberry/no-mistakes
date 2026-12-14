CREATE TYPE status_kind AS ENUM ('active', 'archived');

CREATE TABLE events (
  id integer PRIMARY KEY,
  status status_kind NOT NULL
);

CREATE VIEW filtered_counts AS
SELECT count(*) FILTER (WHERE status = 'active') AS active_count
FROM events;

CREATE VIEW filtered_summary AS
SELECT active_count
FROM filtered_counts;

CREATE VIEW unrelated_view AS
SELECT id
FROM events;

CREATE VIEW unrelated_ordered_view AS
SELECT id AS event_id
FROM events
ORDER BY event_id, 1, id;

CREATE VIEW unrelated_ordinal_only_view AS
SELECT id + 1 AS next_id, id
FROM events
ORDER BY 1, next_id;

CREATE VIEW ordered_enum_view AS
SELECT id
FROM events
ORDER BY status;

DO $$
BEGIN
  IF current_setting('app.drop_status', true) = 'yes' THEN
    EXECUTE 'DROP TYPE status_kind CASCADE';
  END IF;
END;
$$;
