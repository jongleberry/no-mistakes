SET search_path TO public;
CREATE TABLE public.numeric_items (id integer CHECK (id >= 0 AND id < 12));
CREATE TABLE public.only_checks (id integer, code public.token, CHECK (code + 1));
CREATE TABLE public.token_items (
    code public.token,
    flag boolean GENERATED ALWAYS AS (code + 1) STORED,
    CHECK (code + 1)
);
CREATE POLICY token_policy ON public.token_items USING (code + 1);
CREATE FUNCTION public.guard_token() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER token_trigger BEFORE UPDATE ON public.token_items
    FOR EACH ROW WHEN (NEW.code + 1) EXECUTE FUNCTION public.guard_token();
CREATE TABLE public.token_parts (code public.token) PARTITION BY LIST ((code + 1));
DROP FUNCTION IF EXISTS public.compare_token(public.token, integer) CASCADE;
DROP FUNCTION IF EXISTS public.other_compare(public.token, integer) CASCADE;
