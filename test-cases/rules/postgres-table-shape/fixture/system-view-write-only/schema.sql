CREATE TABLE public.accounts (name text, slug text, email text);
CREATE VIEW public.setting_names AS SELECT name FROM pg_catalog.pg_settings;
CREATE VIEW public.account_slugs AS SELECT slug FROM public.accounts;
CREATE VIEW public.visible_account_emails AS
    SELECT account.email FROM reporting.visible_accounts() account
    CROSS JOIN pg_catalog.pg_settings;
