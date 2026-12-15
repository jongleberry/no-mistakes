BEGIN;
DROP INDEX public.accounts_code_idx;
DROP INDEX public.orders_code_idx;
CREATE TABLE public.accounts_shadow (id integer, code text);
CREATE INDEX ON public.accounts_shadow (code);
DO $$ BEGIN
  IF current_setting('migration.optional', true) = 'on' THEN
    CREATE TABLE public.tx_only (id integer);
  END IF;
END $$;
CREATE TABLE public.tx_uncertain (id serial, code text);
CREATE INDEX ON public.tx_uncertain (code);
ROLLBACK;

CREATE TABLE public.after_tx (id serial, code text);
CREATE INDEX ON public.after_tx (code);

DO $$ BEGIN
  IF current_setting('migration.optional', true) = 'on' THEN
    CREATE TABLE staging.opt_tbl (id integer);
  END IF;
END $$;
CREATE TABLE staging.after_stage (id serial, code text);
CREATE INDEX ON staging.after_stage (code);
