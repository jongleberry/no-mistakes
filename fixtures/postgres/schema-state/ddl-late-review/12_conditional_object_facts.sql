CREATE FUNCTION public.optional_annotation() RETURNS integer LANGUAGE sql RETURN 1;
DO $do$
BEGIN
    IF current_setting('application_name') = 'remove_annotation' THEN
        EXECUTE 'DROP FUNCTION public.optional_annotation()';
    END IF;
END;
$do$;
COMMENT ON FUNCTION public.optional_annotation() IS 'runtime annotation';

CREATE TABLE public.optional_key (id integer PRIMARY KEY);
DO $do$
BEGIN
    IF current_setting('application_name') = 'remove_key' THEN
        EXECUTE 'ALTER TABLE public.optional_key DROP CONSTRAINT optional_key_pkey';
    END IF;
END;
$do$;
CREATE TABLE public.implicit_reference (id integer);
ALTER TABLE public.implicit_reference ADD FOREIGN KEY (id) REFERENCES public.optional_key;

CREATE TABLE public.optional_trigger_target (id integer);
CREATE FUNCTION public.original_trigger() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE FUNCTION public.updated_trigger() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER candidate BEFORE INSERT ON public.optional_trigger_target
    FOR EACH ROW EXECUTE FUNCTION public.original_trigger();
DO $do$
BEGIN
    IF current_setting('application_name') = 'replace_trigger' THEN
        EXECUTE 'DROP TRIGGER candidate ON public.optional_trigger_target';
    END IF;
END;
$do$;
CREATE TRIGGER candidate BEFORE INSERT ON public.optional_trigger_target
    FOR EACH ROW EXECUTE FUNCTION public.updated_trigger();
