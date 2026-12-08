CREATE FUNCTION public."AuditFn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE FUNCTION public."Audit.Fn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE FUNCTION "App"."AuditFn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE FUNCTION other."AuditFn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE FUNCTION pg_catalog."SysAudit"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE TABLE accounts (
    id bigint PRIMARY KEY
);
CREATE TRIGGER same_mixed_case
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION public."AuditFn"();
CREATE TRIGGER same_mixed_case_unqualified
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION public."AuditFn"();
CREATE TRIGGER same_dot_name
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION public."Audit.Fn"();
CREATE TRIGGER same_quoted_schema
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION "App"."AuditFn"();
CREATE TRIGGER same_other_schema
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION other."AuditFn"();
CREATE TRIGGER same_pg_catalog_unqualified
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION pg_catalog."SysAudit"();
CREATE TRIGGER drift_case
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION public."AuditFn"();
CREATE TRIGGER drift_unqualified_other_schema
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION other."AuditFn"();
CREATE TRIGGER drift_schema_case
    AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION "App"."AuditFn"();
