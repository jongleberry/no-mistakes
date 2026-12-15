CREATE TABLE public.accounts (id integer PRIMARY KEY);
CREATE TABLE public.orders (account_id integer REFERENCES public.accounts (id), details jsonb);
CREATE TABLE public.invoices (account_id integer REFERENCES public.accounts (id), details jsonb);

DO $$
BEGIN
  IF current_setting('app.add_note', true) = 'yes' THEN
    ALTER TABLE public.orders ADD COLUMN note text;
  END IF;
END
$$;
CREATE TABLE public.events (fingerprint text UNIQUE);
