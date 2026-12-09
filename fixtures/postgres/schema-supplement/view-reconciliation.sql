CREATE TABLE public.accounts (id integer NOT NULL);
CREATE MATERIALIZED VIEW public.cached_account_ids AS SELECT abs(id) AS id FROM public.accounts;
CREATE UNIQUE INDEX cached_account_ids_id_idx ON public.cached_account_ids (id);
CREATE MATERIALIZED VIEW public.drifted_account_ids AS SELECT abs(id) AS id FROM public.accounts;
CREATE UNIQUE INDEX drifted_account_ids_id_idx ON public.drifted_account_ids (id);
CREATE VIEW public.missing_account_ids AS SELECT id FROM public.accounts;
CREATE VIEW public.projected_account_ids AS SELECT id FROM public.accounts;
COMMENT ON VIEW public.projected_account_ids IS 'migration comment';
CREATE VIEW public.reshaped_account_ids AS SELECT id FROM public.accounts WHERE id > 0;
