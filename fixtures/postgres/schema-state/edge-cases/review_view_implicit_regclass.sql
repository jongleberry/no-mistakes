CREATE TABLE public.implicit_oid_source (id integer);
CREATE VIEW public.view_relation_size AS
SELECT pg_catalog.pg_relation_size('public.implicit_oid_source') AS bytes;
CREATE VIEW public.view_table_size AS
SELECT pg_catalog.pg_table_size('implicit_oid_source') AS bytes;
CREATE VIEW public.view_plain_text AS SELECT 'public.implicit_oid_source'::text AS label;
DROP TABLE public.implicit_oid_source CASCADE;
