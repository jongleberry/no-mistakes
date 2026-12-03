CREATE SCHEMA app_ddl;
CREATE SCHEMA app_helpers;
SET search_path = app_ddl, pg_catalog;

CREATE TYPE account_status AS ENUM ('active', 'closed');
COMMENT ON TYPE account_status IS 'Account lifecycle';
CREATE TYPE old_status AS ENUM ('old');
CREATE TABLE accounts (
  id bigint PRIMARY KEY,
  email text UNIQUE,
  quota integer DEFAULT 5,
  legacy integer,
  status account_status NOT NULL,
  previous_status old_status,
  CONSTRAINT quota_nonnegative CHECK (quota >= 0)
);
CREATE INDEX accounts_legacy_idx ON accounts (legacy);
CREATE INDEX accounts_quota_idx ON accounts (quota);
CREATE VIEW legacy_accounts AS SELECT legacy FROM accounts;
CREATE VIEW legacy_summary AS SELECT legacy FROM legacy_accounts;
CREATE POLICY legacy_policy ON accounts USING (legacy IS NOT NULL);
COMMENT ON TABLE accounts IS 'An account';
COMMENT ON COLUMN accounts.email IS 'Primary address';
CREATE TABLE orders (
  id bigint PRIMARY KEY,
  account_id bigint REFERENCES accounts (id) ON DELETE CASCADE,
  email text CONSTRAINT orders_email_fk REFERENCES accounts (email)
);

CREATE TABLE template (
  id bigint NOT NULL,
  note text DEFAULT 'initial',
  CONSTRAINT template_id_check CHECK (id > 0)
);
COMMENT ON COLUMN template.note IS 'Initial note';
CREATE TABLE copied (LIKE template);
CREATE TABLE copied_full (LIKE template INCLUDING ALL);
CREATE TABLE extended (extra integer) INHERITS (template);
CREATE TABLE extended_required (id bigint NOT NULL) INHERITS (template);

CREATE TABLE events (event_id bigint, region integer NOT NULL) PARTITION BY LIST (region);
CREATE TABLE events_default PARTITION OF events DEFAULT PARTITION BY RANGE (event_id);
CREATE TABLE event_region (event_id bigint, region integer NOT NULL) PARTITION BY RANGE (event_id);

CREATE FUNCTION app_helpers.quota_is_valid(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE AS $$ SELECT value > 0 $$;
CREATE FUNCTION app_helpers.default_quota() RETURNS bigint LANGUAGE sql IMMUTABLE AS $$ SELECT 5::bigint $$;
CREATE TABLE quota_settings (
  quota bigint DEFAULT app_helpers.default_quota() CHECK (app_helpers.quota_is_valid(quota)),
  valid boolean GENERATED ALWAYS AS (app_helpers.quota_is_valid(quota)) STORED
);
CREATE INDEX quota_settings_valid_idx ON quota_settings (quota) WHERE app_helpers.quota_is_valid(quota);
CREATE POLICY valid_quota ON quota_settings USING (app_helpers.quota_is_valid(quota));

CREATE FUNCTION adjust_quota() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  NEW.quota := 1;
  RETURN NEW;
END;
$$;
COMMENT ON FUNCTION adjust_quota() IS 'Initialize the quota';
CREATE FUNCTION adjust_quota(new_quota integer) RETURNS integer LANGUAGE sql AS $$ SELECT new_quota $$;
CREATE FUNCTION audit_quota() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END;
$$;
CREATE TRIGGER quota_adjust BEFORE INSERT OR UPDATE OF id ON accounts
FOR EACH ROW EXECUTE FUNCTION adjust_quota();
CREATE TRIGGER quota_audit AFTER INSERT ON accounts FOR EACH ROW
WHEN (NEW.id > 0) EXECUTE FUNCTION audit_quota('auditor''s log', 7);
CREATE TRIGGER event_note AFTER INSERT ON events FOR EACH STATEMENT EXECUTE FUNCTION audit_quota();
CREATE TRIGGER event_note AFTER INSERT ON events_default FOR EACH STATEMENT EXECUTE FUNCTION audit_quota();
CREATE TRIGGER event_row AFTER INSERT ON events FOR EACH ROW EXECUTE FUNCTION audit_quota();
COMMENT ON TRIGGER quota_adjust ON accounts IS 'Initialize a new quota';
ALTER TABLE accounts ENABLE ROW LEVEL SECURITY;
CREATE POLICY read_accounts ON accounts FOR SELECT USING (true);
CREATE POLICY update_accounts ON accounts AS RESTRICTIVE FOR UPDATE USING (true) WITH CHECK (false);
COMMENT ON POLICY read_accounts ON accounts IS 'Allow account reads';

CREATE VIEW active_orders AS SELECT id FROM orders;
COMMENT ON VIEW active_orders IS 'Open to queries';
CREATE MATERIALIZED VIEW order_summary AS SELECT id FROM active_orders WITH NO DATA;
CREATE UNIQUE INDEX order_summary_id_idx ON order_summary (id);
COMMENT ON MATERIALIZED VIEW order_summary IS 'Summary relation';
CREATE VIEW published_summary AS SELECT id FROM order_summary;
