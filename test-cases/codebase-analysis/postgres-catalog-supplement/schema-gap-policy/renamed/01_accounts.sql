CREATE TABLE accounts (id bigint);
CREATE TRIGGER accounts_trigger BEFORE INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION audit_account();
ALTER TABLE accounts RENAME TO accounts_renamed;
