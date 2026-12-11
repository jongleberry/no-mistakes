CREATE SCHEMA audit;
CREATE TABLE jobs (id uuid);
CREATE TABLE audit_log (account uuid);

DO $outer$
BEGIN
    CREATE FUNCTION audit.audit_account() RETURNS trigger LANGUAGE plpgsql AS $body$
    BEGIN
        INSERT INTO audit_log (account) VALUES (NEW.id);
        RETURN NEW;
    END;
    $body$;
END;
$outer$;

CREATE TRIGGER audit_account AFTER INSERT ON jobs
    FOR EACH ROW EXECUTE FUNCTION audit.audit_account();
