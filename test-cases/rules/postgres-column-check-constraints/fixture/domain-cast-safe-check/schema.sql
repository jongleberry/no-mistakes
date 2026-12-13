CREATE DOMAIN public.item_id AS integer;
CREATE FUNCTION public.valid_id(value public.item_id) RETURNS integer
LANGUAGE sql IMMUTABLE AS 'SELECT 1';

CREATE TABLE public.labels (label text);
INSERT INTO public.labels VALUES ('sample');
ALTER TABLE public.labels ADD CONSTRAINT deferred_label
    CHECK (pg_catalog.length(label::pg_catalog.text) > 0) NOT VALID;

CREATE SCHEMA staging;
SET search_path TO staging, public;
ALTER TABLE public.labels VALIDATE CONSTRAINT deferred_label;
CREATE TABLE public.deferred_items (
    id integer, item_count integer,
    CHECK (item_count >= 0 AND public.valid_id(id::item_id) > 0)
);

CREATE SCHEMA intake;
SET search_path TO intake, public;
ALTER TABLE public.labels ADD CONSTRAINT immediate_label
    CHECK (pg_catalog.length(label::pg_catalog.text) > 0);
CREATE TABLE public.immediate_items (
    id integer, item_count integer,
    CHECK (item_count >= 0 AND public.valid_id(id::item_id) > 0)
);

DROP FUNCTION public.valid_id(public.item_id) CASCADE;
