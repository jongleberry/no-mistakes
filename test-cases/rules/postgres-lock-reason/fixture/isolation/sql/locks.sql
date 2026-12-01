BEGIN ISOLATION LEVEL SERIALIZABLE;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
-- lock-reason: prevents: double refund; writer: refund worker retry
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;
COMMIT;

BEGIN;
SET TRANSACTION ISOLATION LEVEL SERIALIZABLE;
-- lock-reason: prevents: repeated conflict responses; writer: request retry; category: ux
SELECT pg_advisory_xact_lock($1);
ROLLBACK;

BEGIN ISOLATION LEVEL READ COMMITTED;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;

-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;


SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
BEGIN;
SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
ROLLBACK;
BEGIN;
-- lock-reason: prevents: repeated conflict responses; writer: request retry; category: ux;
-- Use the same row lock ordering as the retry path.
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
SET default_transaction_isolation = 'serializable';
BEGIN;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
SET TRANSACTION ISOLATION LEVEL READ COMMITTED;
BEGIN ISOLATION LEVEL SERIALIZABLE;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;

SET TRANSACTION ISOLATION LEVEL SERIALIZABLE;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;

BEGIN ISOLATION LEVEL READ COMMITTED;
BEGIN ISOLATION LEVEL SERIALIZABLE;
BEGIN;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
DISCARD ALL;
BEGIN;
-- lock-reason: category: ux; prevents: repeated conflict responses; writer: request retry
SELECT id FROM jobs WHERE id = $1 FOR UPDATE;
COMMIT;
