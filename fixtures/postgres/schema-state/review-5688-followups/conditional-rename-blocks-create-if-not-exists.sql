CREATE TABLE public.old_accounts (legacy text);
CREATE TABLE public.old_reset (legacy text);

DO $$
BEGIN
    IF current_setting('app.migrate', true) = 'on' THEN
        ALTER TABLE public.old_accounts RENAME TO accounts;
        ALTER TABLE public.old_reset RENAME TO reset_accounts;
    END IF;
END
$$;

CREATE TABLE IF NOT EXISTS public.accounts (id integer PRIMARY KEY);
CREATE TABLE IF NOT EXISTS public.unrelated_tbl (id integer PRIMARY KEY);

DROP TABLE IF EXISTS public.reset_accounts;
CREATE TABLE IF NOT EXISTS public.reset_accounts (id integer PRIMARY KEY);
