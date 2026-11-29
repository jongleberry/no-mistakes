WITH shared_id AS MATERIALIZED (SELECT $1::uuid AS id)
SELECT id FROM shared_id;

WITH shared_id AS NOT MATERIALIZED (SELECT $1::uuid AS id)
SELECT id FROM shared_id;

WITH shared_id AS MATERIALIZED (SELECT id FROM events)
SELECT id FROM shared_id;

WITH shared_id AS MATERIALIZED (SELECT $1::uuid AS id WHERE false)
SELECT id FROM shared_id;

SELECT count(state = 'active') FROM events;
SELECT pg_catalog.count(is_active::boolean) FROM events;
SELECT count(DISTINCT state = 'active') FROM events;
SELECT count(is_active) FROM events;
SELECT count(*) FILTER (WHERE state = 'active') FROM events;
SELECT reporting.count(state = 'active') FROM events;
