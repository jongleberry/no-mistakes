INSERT INTO public.orders (account_id, details) VALUES ($1, jsonb_build_object('accountId', $1));
INSERT INTO public.invoices (details) VALUES (jsonb_build_object('accountId', $1));
INSERT INTO public.orders (details) VALUES (jsonb_build_object('accountId', $1));
