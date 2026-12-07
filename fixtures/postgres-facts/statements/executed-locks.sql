SELECT id FROM parents FOR UPDATE;
LOCK TABLE parents IN SHARE MODE;
SELECT pg_advisory_xact_lock(id) FROM parents;
WITH active AS (SELECT id FROM parents FOR UPDATE) SELECT id FROM active;
PREPARE p AS SELECT pg_advisory_xact_lock(1);
WITH unused AS (SELECT id FROM parents FOR UPDATE) SELECT 1;
WITH unused AS (SELECT pg_advisory_xact_lock(1)) SELECT 1;
EXPLAIN SELECT pg_advisory_xact_lock(1);
SELECT pg_advisory_xact_lock(1) LIMIT 0;
