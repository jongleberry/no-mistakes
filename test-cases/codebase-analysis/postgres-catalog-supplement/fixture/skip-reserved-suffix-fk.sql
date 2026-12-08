CREATE TABLE public.users (
  tenant_id integer NOT NULL,
  id bigint PRIMARY KEY,
  UNIQUE (tenant_id, id)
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

CREATE TABLE public.composite_links (
  tenant_id integer NOT NULL,
  user_id integer NOT NULL,
  FOREIGN KEY (tenant_id, user_id) REFERENCES public.users (tenant_id, id)
);

DROP TYPE IF EXISTS public.order_status CASCADE;
