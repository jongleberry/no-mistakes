CREATE TABLE accounts (
    id bigint NOT NULL,
    email text
);
CREATE TABLE account_archive (LIKE missing_accounts INCLUDING ALL);
CREATE INDEX accounts_email_idx ON accounts (email);
CREATE TRIGGER archive_audit AFTER INSERT ON account_archive
    FOR EACH ROW EXECUTE FUNCTION audit_archive();
DO $$ BEGIN IF true THEN ALTER TABLE account_archive ALTER COLUMN id TYPE text; ALTER TABLE account_archive ENABLE ROW LEVEL SECURITY; END IF; END $$;
