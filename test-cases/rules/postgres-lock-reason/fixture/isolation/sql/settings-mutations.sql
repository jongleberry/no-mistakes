SET SESSION default_transaction_isolation = 'read committed';
UPDATE pg_catalog.pg_settings AS s SET (setting) = ROW('4MB') WHERE s.name = 'work_mem';
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(1);
COMMIT;

UPDATE pg_catalog.pg_settings SET setting = 'serializable'
WHERE 'default_transaction_isolation' = name AND context = 'user';
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(2);
COMMIT;

BEGIN ISOLATION LEVEL SERIALIZABLE;
UPDATE pg_catalog.pg_settings AS s SET setting = x.level
FROM (VALUES ('read committed')) x(level)
WHERE s.name = 'default_transaction_isolation';
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(3);
COMMIT;

SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false)
GROUP BY generate_series(1, 0);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(4);
COMMIT;

SET SESSION default_transaction_isolation = 'repeatable read';
BEGIN READ ONLY;
SET transaction_isolation TO 'serializable';
SAVEPOINT checkpoint;
RELEASE SAVEPOINT checkpoint;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(5);
COMMIT;

RESET default_transaction_isolation;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(6);
COMMIT;

SET SESSION default_transaction_isolation TO 'serializable';
RESET SESSION AUTHORIZATION;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(7);
COMMIT;

RESET ALL;
SET default_transaction_isolation TO DEFAULT;
SELECT pg_catalog.set_config('default_transaction_isolation', current_setting('default_transaction_isolation'), false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(8);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT pg_catalog.set_config('default_transaction_isolation'::text, 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(9);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT CASE WHEN false THEN pg_catalog.set_config(
    'default_' || 'transaction_isolation', 'serializable', false
) END;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(10);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT pg_catalog.set_config('work_mem', '4MB', false);
UPDATE pg_settings SET setting = '4MB' WHERE name = 'work_mem';
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(11);
COMMIT;

UPDATE pg_settings SET setting = 'serializable' WHERE name = 'default_transaction_isolation';
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(12);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT set_config('work_mem', '4MB', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(13);
COMMIT;

SELECT set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(14);
COMMIT;

SET default_transaction_isolation TO 'serializable';
SELECT DISTINCT ON (generate_series(1, 0))
    pg_catalog.set_config('default_transaction_isolation', 'read committed', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(15);
COMMIT;

CREATE TEMP TABLE lock_setting_items(id integer);
INSERT INTO lock_setting_items VALUES (1);
SET default_transaction_isolation TO 'read committed';
UPDATE lock_setting_items SET id = id WHERE id = 1
RETURNING pg_catalog.set_config('work_mem', '4MB', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(16);
COMMIT;

UPDATE lock_setting_items SET id = id WHERE id = 1
RETURNING pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(17);
COMMIT;

SET default_transaction_isolation TO 'read committed';
EXPLAIN ANALYZE
SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
EXPLAIN (ANALYZE false)
SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(18);
COMMIT;

EXPLAIN (ANALYZE true)
SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false);
EXPLAIN
SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(19);
COMMIT;

SET default_transaction_isolation = serializable;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(101);
COMMIT;

SET default_transaction_isolation = 'read committed';
BEGIN;
SET transaction_isolation = serializable;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(102);
COMMIT;

SET default_transaction_isolation = 'read committed';
SELECT * FROM pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(103);
COMMIT;

SET default_transaction_isolation = 'read committed';
SELECT * FROM LATERAL pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(104);
COMMIT;

SET default_transaction_isolation = 'read committed';
SELECT * FROM pg_catalog.set_config('work_mem', '4MB', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(105);
COMMIT;
