CREATE SEQUENCE public.account_ids;
CREATE TABLE public.accounts (
    id integer DEFAULT nextval('public.account_ids'),
    "displayName" text
);
DROP SEQUENCE public.account_ids CASCADE;
CREATE TABLE public.known_bad (
    id integer,
    "badName" text
);
