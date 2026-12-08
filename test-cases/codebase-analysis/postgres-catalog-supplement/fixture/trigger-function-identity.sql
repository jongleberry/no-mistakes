CREATE FUNCTION other."AuditFn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE FUNCTION public."Audit.Fn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE TABLE accounts (
    id bigint PRIMARY KEY
);
CREATE TRIGGER audit_accounts
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION other."AuditFn"();
CREATE TRIGGER dot_accounts
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION public."Audit.Fn"();
