CREATE FUNCTION public."AuditFn"() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$;
CREATE TABLE public.orders (
    id bigint PRIMARY KEY
);
CREATE TRIGGER qual_match
    AFTER INSERT ON public.orders
    FOR EACH ROW EXECUTE FUNCTION public."AuditFn"();
CREATE TRIGGER unqual_match
    AFTER INSERT ON public.orders
    FOR EACH ROW EXECUTE FUNCTION public."AuditFn"();
CREATE TRIGGER unqual_case_drift
    AFTER INSERT ON public.orders
    FOR EACH ROW EXECUTE FUNCTION public."AuditFn"();
