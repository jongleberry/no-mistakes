CREATE TABLE public.accounts (
  id integer PRIMARY KEY,
  "displayName" text NOT NULL,
  status public.order_status
);
DROP TYPE IF EXISTS public.order_status CASCADE;
