CREATE TABLE public.users (
  id bigint PRIMARY KEY
);

CREATE TABLE public.orders (
  id integer PRIMARY KEY,
  user_id integer NOT NULL REFERENCES public.users (id),
  orphan_user_id integer NOT NULL,
  status public.order_status,
  UNIQUE (id, user_id)
);

CREATE TABLE public.order_items (
  order_id integer NOT NULL,
  user_id integer NOT NULL,
  FOREIGN KEY (order_id, user_id) REFERENCES public.orders (id, user_id)
);

DROP TYPE IF EXISTS public.order_status CASCADE;
