CREATE TABLE public.accounts (account_id integer PRIMARY KEY);
CREATE TABLE public.profiles (profile_id integer PRIMARY KEY);
CREATE TABLE public.pending_items AS SELECT account_id FROM public.accounts;
