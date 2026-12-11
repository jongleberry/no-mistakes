CREATE TABLE public.implicit_accounts (id account_id);
SET search_path TO audit, public;
CREATE TABLE public.accounts (
    original account_id,
    changed integer
);
SET search_path TO public;
ALTER TABLE public.accounts ALTER COLUMN changed TYPE account_id;
ALTER TABLE public.accounts ADD COLUMN added account_id;
SET search_path TO audit, public;
ALTER TABLE public.accounts ADD COLUMN outside account_id DEFAULT 'open';
ALTER TABLE public.accounts ADD COLUMN different_default account_id DEFAULT 'open';
ALTER TABLE public.accounts ADD COLUMN missing_default account_id DEFAULT 'open';
SET search_path TO public;
ALTER TABLE public.accounts ADD COLUMN excluded account_id;
RESET search_path;
ALTER TABLE public.accounts ADD COLUMN reset_path account_id;
BEGIN;
SET LOCAL search_path TO public;
ALTER TABLE public.accounts ADD COLUMN local_excluded account_id;
COMMIT;
ALTER TABLE public.accounts ADD COLUMN restored_path account_id;
SET search_path TO public;
SET search_path TO DEFAULT;
ALTER TABLE public.accounts ADD COLUMN default_path account_id;
