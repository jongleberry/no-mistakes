CREATE TABLE public.parser_bad_input (id integer);
CREATE FUNCTION public.parser_bad_input_fn() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER broken_argument BEFORE INSERT ON public.parser_bad_input
    FOR EACH ROW EXECUTE FUNCTION public.parser_bad_input_fn(1 + 2);
CREATE TRIGGER retained BEFORE INSERT ON public.parser_bad_input
    FOR EACH ROW EXECUTE FUNCTION public.parser_bad_input_fn();
COMMENT ON TRIGGER retained ON public.parser_bad_input IS 'first' 'second';
CREATE TABLE public.parser_after_malformed (id integer);
