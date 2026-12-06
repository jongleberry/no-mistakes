CREATE TABLE public.external_policy_table (id integer);
CREATE POLICY legacy_policy ON public.external_policy_table USING (true);
CREATE POLICY other_policy ON public.external_policy_table USING (true);
CREATE FUNCTION public.external_trigger() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER legacy_trigger BEFORE INSERT ON public.external_policy_table
    FOR EACH ROW EXECUTE FUNCTION public.external_trigger();
CREATE TABLE public.historical_owner_table (id integer);
CREATE INDEX historical_index ON public.external_policy_table (id);
CREATE SEQUENCE public.historical_comment_target;
