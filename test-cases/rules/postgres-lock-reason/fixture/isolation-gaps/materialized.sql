SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
CREATE VIEW ordinary_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false) AS level;
CREATE MATERIALIZED VIEW deferred_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false) AS level
  WITH /* delay population */ NO DATA;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(2);
COMMIT;

CREATE MATERIALIZED VIEW populated_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false) AS level;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(3);
COMMIT;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
CREATE MATERIALIZED VIEW explicit_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false) AS level
  WITH DATA;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(4);
COMMIT;

CREATE MATERIALIZED VIEW IF NOT EXISTS conditional_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false) AS level;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(5);
COMMIT;

SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
EXPLAIN CREATE MATERIALIZED VIEW explained_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false) AS level
  WITH DATA;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(6);
COMMIT;

EXPLAIN ANALYZE CREATE MATERIALIZED VIEW executed_settings AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'serializable', false) AS level
  WITH DATA;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(7);
COMMIT;

EXPLAIN ANALYZE CREATE MATERIALIZED VIEW deferred_explain AS
  SELECT pg_catalog.set_config('default_transaction_isolation', 'read committed', false) AS level
  WITH NO DATA;
BEGIN;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
SELECT pg_advisory_xact_lock(8);
COMMIT;
