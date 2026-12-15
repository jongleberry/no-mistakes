CREATE VIEW public.text AS SELECT * FROM external.widgets;
SET search_path TO public, pg_catalog;
CREATE TABLE public.envelopes (payload text, label pg_catalog.text);
