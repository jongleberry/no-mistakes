CREATE TEMP TABLE phase_probe (id integer, marker text);
INSERT INTO phase_probe (id) VALUES (1);
SET default_transaction_isolation = 'read committed';
ALTER TABLE phase_probe ALTER COLUMN marker SET DEFAULT
  pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(53);
COMMIT;

ALTER TABLE phase_probe ADD COLUMN rewritten text DEFAULT
  pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(54);
COMMIT;

SET default_transaction_isolation = 'read committed';
ALTER TABLE phase_probe ALTER COLUMN id TYPE text
USING pg_catalog.set_config('default_transaction_isolation', 'serializable', false);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(57);
COMMIT;

SET default_transaction_isolation = 'read committed';
ALTER TABLE phase_probe ALTER COLUMN id TYPE text USING upper(id);
BEGIN;
-- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
SELECT pg_advisory_xact_lock(58);
COMMIT;
