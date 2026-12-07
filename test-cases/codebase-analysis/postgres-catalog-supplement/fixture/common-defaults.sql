CREATE TABLE public.typed_defaults (
    id integer PRIMARY KEY,
    status varchar(20) NOT NULL DEFAULT 'pending',
    country char(2) NOT NULL DEFAULT 'us',
    label text NOT NULL DEFAULT 'ok',
    amount numeric(10, 2) NOT NULL DEFAULT 1.23,
    retries integer NOT NULL DEFAULT 0,
    active boolean NOT NULL DEFAULT true
);
