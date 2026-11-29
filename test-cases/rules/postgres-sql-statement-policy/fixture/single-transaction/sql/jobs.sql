SELECT 'BEGIN; COMMIT';
BEGIN;
UPDATE jobs SET claimed = true WHERE id = 42;
COMMIT;

START TRANSACTION;
SELECT id FROM jobs WHERE claimed = true;
END;

BEGIN;
SELECT id FROM jobs;
UPDATE jobs SET claimed = false WHERE id = 42;
COMMIT;

BEGIN ISOLATION LEVEL REPEATABLE READ;
SELECT id FROM jobs;
COMMIT;

BEGIN;
SAVEPOINT task;
SELECT id FROM jobs;
COMMIT;

BEGIN;
DELETE FROM jobs WHERE id = 42;
ROLLBACK;

BEGIN;
SELECT id FROM jobs;
COMMIT AND CHAIN;
SELECT id FROM jobs;
COMMIT;

-- no-mistakes-disable-next-line postgres-sql-statement-policy
BEGIN;
SELECT id FROM jobs;
COMMIT;

BEGIN;
UPDATE jobs SET claimed = true WHERE id = 42;
DO $body$ BEGIN PERFORM pg_notify('jobs', 'claimed'); END $body$;
COMMIT;

DO $body$ BEGIN PERFORM 1; END $body$; BEGIN; SELECT id FROM jobs; COMMIT;
BEGIN; SELECT id FROM jobs; COMMIT; DO $body$ BEGIN PERFORM 1; END $body$;
BEGIN; SELECT id FROM jobs; DO $body$ BEGIN PERFORM 1; END $body$; COMMIT;
