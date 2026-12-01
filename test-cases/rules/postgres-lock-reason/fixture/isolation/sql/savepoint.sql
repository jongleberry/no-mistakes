BEGIN ISOLATION LEVEL SERIALIZABLE;
SAVEPOINT before_change;
SET TRANSACTION ISOLATION LEVEL READ COMMITTED;
ROLLBACK TO SAVEPOINT before_change;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(1);
COMMIT;
