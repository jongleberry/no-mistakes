SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(1);
COMMIT;

SELECT pg_catalog.set_config('default_transaction_isolation', $1, false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(2);
COMMIT;
