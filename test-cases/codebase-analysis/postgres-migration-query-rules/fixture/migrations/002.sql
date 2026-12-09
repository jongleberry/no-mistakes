ALTER TABLE accounts RENAME COLUMN label TO display_name;
ALTER TABLE events ADD COLUMN created_at timestamptz NOT NULL;
DROP INDEX accounts_label_id_idx;
CREATE VIEW account_summary AS SELECT id, display_name FROM accounts;

-- The billing extension owns billing.account_sync.
CREATE FUNCTION notify_account_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RETURN NEW;
END;
$$;
CREATE CONSTRAINT TRIGGER accounts_sync AFTER INSERT ON accounts FROM billing.account_sync
FOR EACH ROW EXECUTE FUNCTION notify_account_change();

CREATE SCHEMA audit;
CREATE TABLE audit.external_events (id bigint);
DO $$
BEGIN
    IF current_setting('app.audit_id_as_text', true) = 'on' THEN
        EXECUTE 'ALTER TABLE audit.external_events ALTER COLUMN id TYPE text';
    END IF;
END;
$$;
