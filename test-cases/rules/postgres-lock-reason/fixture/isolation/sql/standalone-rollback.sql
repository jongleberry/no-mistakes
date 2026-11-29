SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
BEGIN;
COMMIT;
ROLLBACK;
BEGIN;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT pg_advisory_xact_lock(1);
END;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
BEGIN;
COMMIT;
DISCARD ALL;
ROLLBACK;
BEGIN;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT pg_advisory_xact_lock(2);
ROLLBACK;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
BEGIN;
COMMIT;
SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
ROLLBACK;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(3);
ROLLBACK;
