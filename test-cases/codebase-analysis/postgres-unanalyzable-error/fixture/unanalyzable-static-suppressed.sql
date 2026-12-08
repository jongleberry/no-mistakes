CREATE TABLE public.accounts (
    id integer,
    "displayName" text
);
CREATE TABLE public.opaque_notes (
    id integer
);
-- no-mistakes-disable-next-line postgres-column-naming: extension-owned operation
ALTER TABLE public.opaque_notes DISABLE RULE noop;
