SET default_transaction_isolation = 'read committed';
PREPARE prepared_isolation AS SELECT pg_catalog.set_config(
  'default_transaction_isolation', 'serializable', false
);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(60);
COMMIT;

EXPLAIN EXECUTE prepared_isolation;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(61);
COMMIT;

EXECUTE prepared_isolation;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(62);
COMMIT;

SET default_transaction_isolation = 'read committed';
EXPLAIN ANALYZE EXECUTE prepared_isolation;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(63);
COMMIT;

SET default_transaction_isolation = 'read committed';
PREPARE safe_plan AS SELECT 1;
EXECUTE safe_plan;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(64);
COMMIT;

DEALLOCATE safe_plan;
EXECUTE safe_plan;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(65);
COMMIT;

SET default_transaction_isolation = 'read committed';
PREPARE safe_plan AS SELECT 1;
DEALLOCATE ALL;
EXECUTE safe_plan;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(66);
COMMIT;

SET default_transaction_isolation = 'read committed';
EXECUTE unseen_plan;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(67);
COMMIT;

PREPARE safe_plan AS SELECT 1;
DISCARD ALL;
SET default_transaction_isolation = 'read committed';
EXECUTE safe_plan;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(68);
COMMIT;
