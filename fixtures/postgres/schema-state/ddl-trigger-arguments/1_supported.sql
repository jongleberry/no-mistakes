CREATE TABLE public.argument_examples (id integer);
CREATE FUNCTION public.record_argument() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER records_values BEFORE INSERT ON public.argument_examples
    FOR EACH ROW EXECUTE FUNCTION public.record_argument(
        SELECT, NULL, FaLsE, "CamelCase", 00042, 00042.0, 2_147_483_647, 002147483648,
        'regular', E'escaped\nline', U&'caf\00E9', $tag$dollar, quote's$tag$,
        'line one '
        'line two'
    );
