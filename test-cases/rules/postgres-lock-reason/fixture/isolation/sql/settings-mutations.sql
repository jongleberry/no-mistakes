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
