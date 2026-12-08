CREATE TABLE public.accounts (
    id integer,
    "displayName" text
);
CREATE TABLE audit.opaque_notes (
    id integer
);
ALTER TABLE audit.opaque_notes DISABLE RULE noop;
