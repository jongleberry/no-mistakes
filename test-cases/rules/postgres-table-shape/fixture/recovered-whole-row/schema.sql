CREATE SCHEMA audit;
CREATE TABLE public.accounts (payload text);
CREATE TABLE audit.accounts (payload text);
CREATE MATERIALIZED VIEW public.account_rows AS
    SELECT row_to_json(a.*) AS account FROM public.accounts AS a;
