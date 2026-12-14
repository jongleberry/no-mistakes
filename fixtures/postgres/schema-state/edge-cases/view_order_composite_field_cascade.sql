CREATE TYPE detail AS (status integer);

CREATE TABLE events (
  id integer,
  details detail,
  status text
);

CREATE VIEW composite_ordered AS
SELECT id
FROM events
ORDER BY (details).status;

ALTER TABLE events DROP COLUMN status CASCADE;
