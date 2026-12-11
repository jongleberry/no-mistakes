CREATE TABLE public.accounts (
    status public._account_state,
    sent_at timestamptz,
    failed_at timestamptz
);

CREATE TABLE public.deliveries (
    status public._account_state,
    state public.account_state,
    sent_at timestamptz,
    failed_at timestamptz
);

CREATE TABLE public.invoices (
    status text CHECK (status IN ('new', 'sent'))
);

CREATE TABLE public.payments (
    status text CHECK (status IN ('new', 'sent'))
);

CREATE TABLE public.shipments (
    state public.finite_state CHECK (state IN ('new', 'sent'))
);
