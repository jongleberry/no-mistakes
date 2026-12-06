CREATE TABLE public.parser_trigger_source (id integer);
CREATE TABLE public.parser_trigger_reference (id integer);
CREATE FUNCTION public.parser_notify() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE CONSTRAINT TRIGGER parser_ref
    AFTER UPDATE OF id ON public.parser_trigger_source
    FROM public.parser_trigger_reference DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE PROCEDURE public.parser_notify(FALSE, "QuotedArg", E'hello\nworld');
ALTER TABLE public.parser_trigger_reference RENAME TO parser_trigger_reference_new;
ALTER TABLE public.parser_trigger_source RENAME COLUMN id TO new_id;
COMMENT ON TRIGGER parser_ref ON public.parser_trigger_source IS 'observes reference';
