CREATE TABLE public.review_policy_source (renamed_id integer);
CREATE FUNCTION public.review_nop() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER review_trigger BEFORE INSERT ON public.review_policy_source
    FOR EACH ROW EXECUTE FUNCTION public.review_nop();
COMMENT ON TRIGGER review_trigger ON public.review_policy_source IS U&'caf\00E9';
