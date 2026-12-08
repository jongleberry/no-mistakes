CREATE TABLE public.accounts (
    id integer,
    "displayName" text
);
CREATE TABLE public.opaque_notes (
    id integer
);
ALTER TABLE public.opaque_notes DISABLE RULE noop;
