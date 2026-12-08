CREATE TABLE public.accounts (
    id integer
);
CREATE VIEW public.account_ids AS SELECT abs(id) AS id FROM accounts;
