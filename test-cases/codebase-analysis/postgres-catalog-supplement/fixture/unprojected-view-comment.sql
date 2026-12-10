CREATE TABLE public.accounts (id integer NOT NULL);
CREATE VIEW public.account_ids AS SELECT abs(id) AS id FROM public.accounts;
COMMENT ON VIEW public.account_ids IS NULL;
