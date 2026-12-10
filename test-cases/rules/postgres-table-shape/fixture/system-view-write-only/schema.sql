CREATE TABLE public.accounts (name text, slug text);
CREATE VIEW public.setting_names AS SELECT name FROM pg_catalog.pg_settings;
CREATE VIEW public.account_slugs AS SELECT slug FROM public.accounts;
