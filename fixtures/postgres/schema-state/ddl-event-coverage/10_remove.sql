SET search_path = app_ddl, pg_catalog;

ALTER TABLE customers ALTER COLUMN quota DROP NOT NULL, ALTER COLUMN quota DROP DEFAULT;
ALTER TABLE customers DROP CONSTRAINT accounts_login_key CASCADE;
ALTER TABLE customers DROP CONSTRAINT customers_quota_positive;
ALTER TABLE customers ENABLE TRIGGER quota_adjust;
ALTER TABLE customers ENABLE REPLICA TRIGGER quota_audit;
ALTER TABLE customers NO FORCE ROW LEVEL SECURITY;
ALTER TABLE events DETACH PARTITION event_region;
DROP TABLE events_default;
DROP TYPE old_status CASCADE;
DROP POLICY update_accounts ON customers;
DROP FUNCTION adjust_quota(integer);
DROP MATERIALIZED VIEW order_summary CASCADE;
DROP VIEW quota_view CASCADE;
COMMENT ON COLUMN customers.login IS NULL;
