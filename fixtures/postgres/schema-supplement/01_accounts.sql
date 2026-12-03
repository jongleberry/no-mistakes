CREATE TABLE accounts (
    id bigint NOT NULL,
    email text
);
CREATE TABLE account_archive (LIKE accounts INCLUDING ALL);
CREATE INDEX accounts_email_idx ON accounts (email);
CREATE TRIGGER archive_audit AFTER INSERT ON account_archive
    FOR EACH ROW EXECUTE FUNCTION audit_archive();
