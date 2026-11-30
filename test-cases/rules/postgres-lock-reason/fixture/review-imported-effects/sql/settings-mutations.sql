SET default_transaction_isolation TO 'read committed';
CREATE TEMP TABLE isolation_probe AS
SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
CREATE TEMP TABLE isolation_probe_no_data AS
SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false)
WITH NO DATA;
CREATE TEMP VIEW isolation_probe_view AS
SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(20);
COMMIT;

CREATE TEMP TABLE IF NOT EXISTS isolation_probe AS
SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(21);
COMMIT;

SET default_transaction_isolation TO 'read committed';
COPY (SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false))
TO STDOUT;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(22);
COMMIT;

COPY (
  SELECT pg_catalog.set_config('default_transaction_isolation', lower('SERIALIZABLE'), false)
) TO STDOUT;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(23);
COMMIT;

COPY (
  SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', 1 = 0)
) TO STDOUT;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(24);
COMMIT;

PREPARE isolation_plan(text) AS SELECT $1;
SET default_transaction_isolation TO 'read committed';
EXECUTE isolation_plan(pg_catalog.set_config('default_transaction_isolation', 'serializable', false));
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(25);
COMMIT;

SET default_transaction_isolation TO 'read committed';
EXPLAIN EXECUTE isolation_plan(
  pg_catalog.set_config('default_transaction_isolation', 'serializable', false)
);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(26);
COMMIT;

SET default_transaction_isolation TO 'read committed';
CALL pg_temp.keep_setting(pg_catalog.set_config(E'default_transaction_isolation', 'serializable', false));
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(27);
COMMIT;

SET default_transaction_isolation TO 'read committed';
UPDATE postgres.pg_catalog.pg_settings SET setting = 'serializable'
WHERE name = lower('DEFAULT_TRANSACTION_ISOLATION')
  AND name LIKE 'default_transaction_isolation';
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(28);
COMMIT;

CREATE TEMP TABLE pg_settings (name text, setting text);
SET default_transaction_isolation TO 'read committed';
UPDATE pg_temp.pg_settings SET setting = 'serializable'
WHERE name = 'default_transaction_isolation';
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(29);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT postgres.pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(30);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT coalesce(postgres.pg_catalog.set_config('default_transaction_isolation', 'serializable', false), 'read committed');
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(31);
COMMIT;

SET default_transaction_isolation TO 'read committed';
SELECT postgres.pg_temp.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(32);
COMMIT;
