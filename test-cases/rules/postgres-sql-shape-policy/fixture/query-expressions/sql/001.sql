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

WITH signed AS MATERIALIZED (SELECT -1 AS negative, +1 AS positive)
SELECT negative, positive FROM signed;
WITH per_call AS MATERIALIZED (SELECT -random() AS sample)
SELECT sample FROM per_call;
SELECT count(is_active IS UNKNOWN) FROM events;
SELECT count(is_active IS NOT UNKNOWN) FROM events;
SELECT count(id = ANY($1::int[])) FROM events;
SELECT count(id <> ALL($1::int[])) FROM events;

WITH typed_day AS MATERIALIZED (SELECT DATE '2026-01-01' AS day)
SELECT day FROM typed_day;
WITH cast_text AS MATERIALIZED (SELECT 'x'::text AS label)
SELECT label FROM cast_text;

SELECT count(state ~ '^active') FROM events;
SELECT count(state ~* '^active') FROM events;
SELECT count(state !~ '^active') FROM events;
SELECT count(state !~* '^active') FROM events;
SELECT count(state ~~ 'act%') FROM events;
SELECT count(state ~~* 'act%') FROM events;
SELECT count(state !~~ 'act%') FROM events;
SELECT count(state !~~* 'act%') FROM events;
SELECT count(state SIMILAR TO '(active|ready)') FROM events;
