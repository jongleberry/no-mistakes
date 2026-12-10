CREATE TABLE accounts (
    id bigint NOT NULL
);
CREATE TABLE audit_events (
    id bigint NOT NULL
);
CREATE VIEW account_audit AS
SELECT accounts.* FROM accounts JOIN audit_events USING (id);
