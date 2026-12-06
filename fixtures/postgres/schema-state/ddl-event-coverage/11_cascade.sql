SET search_path = app_ddl, pg_catalog;

DROP FUNCTION adjust_quota() CASCADE;
DROP TRIGGER quota_audit ON customers;
DROP FUNCTION audit_quota() CASCADE;
DROP FUNCTION app_helpers.quota_is_valid(bigint), app_helpers.default_quota() CASCADE;
DROP TABLE orders CASCADE;
DROP TYPE account_status CASCADE;
ALTER TABLE customers DISABLE ROW LEVEL SECURITY;
