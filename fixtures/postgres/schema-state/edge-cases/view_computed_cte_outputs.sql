CREATE TABLE events (
  id integer PRIMARY KEY,
  name text NOT NULL
);

CREATE VIEW flagged_counts AS
WITH flagged AS (
  SELECT id, id > 0 AS active
  FROM events
)
SELECT count(*) FILTER (WHERE active) AS active_count
FROM flagged;

CREATE VIEW selected_flag AS
WITH flagged AS (
  SELECT id, id > 0 AS active
  FROM events
)
SELECT id, active
FROM flagged;
