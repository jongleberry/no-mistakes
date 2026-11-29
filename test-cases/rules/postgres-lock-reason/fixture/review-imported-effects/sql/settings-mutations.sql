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
