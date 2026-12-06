SET search_path = app_ddl, pg_catalog;

ALTER TYPE account_status ADD VALUE 'pending' BEFORE 'active';
ALTER TYPE account_status ADD VALUE IF NOT EXISTS 'closed';
ALTER TYPE account_status ADD VALUE 'archived' AFTER 'closed';
ALTER TABLE accounts DROP COLUMN legacy CASCADE;
ALTER TABLE accounts ALTER COLUMN quota TYPE bigint;
ALTER TABLE accounts ALTER COLUMN quota SET NOT NULL, ALTER COLUMN quota SET DEFAULT 9;
ALTER TABLE accounts RENAME COLUMN email TO login;
ALTER TABLE accounts RENAME CONSTRAINT accounts_email_key TO accounts_login_key;
ALTER TABLE accounts RENAME TO customers;
ALTER TABLE customers ADD CONSTRAINT customers_quota_positive CHECK (quota > 0) NOT VALID;
ALTER TABLE customers VALIDATE CONSTRAINT customers_quota_positive;
ALTER TABLE customers ADD UNIQUE (quota);
ALTER TABLE events ATTACH PARTITION event_region FOR VALUES IN (1);
ALTER TABLE events DISABLE TRIGGER ALL;
ALTER TABLE template ALTER COLUMN id DROP NOT NULL;
ALTER POLICY update_accounts ON customers TO PUBLIC USING (quota >= 0);
ALTER TABLE customers DISABLE TRIGGER quota_adjust;
ALTER TABLE customers ENABLE ALWAYS TRIGGER quota_audit;
ALTER TABLE customers FORCE ROW LEVEL SECURITY;
CREATE VIEW quota_view AS SELECT quota FROM customers;
CREATE VIEW quota_dashboard AS SELECT quota FROM quota_view;

CREATE OR REPLACE FUNCTION adjust_quota() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  NEW.quota := 2;
  RETURN NEW;
END;
$$;
