CREATE TABLE public.implicit_oid_source (id integer);
CREATE VIEW public.view_relation_size AS
SELECT pg_catalog.pg_relation_size('public.implicit_oid_source') AS bytes;
CREATE VIEW public.view_table_size AS
SELECT pg_catalog.pg_table_size('implicit_oid_source') AS bytes;
CREATE VIEW public.view_plain_text AS SELECT 'public.implicit_oid_source'::text AS label;
CREATE SCHEMA local_storage;
CREATE FUNCTION local_storage.pg_relation_size(text) RETURNS bigint LANGUAGE sql RETURN 1;
CREATE VIEW public.non_catalog_view_size AS
SELECT local_storage.pg_relation_size('public.implicit_oid_source'::text) AS bytes;
CREATE TABLE public.runtime_relation_oid (relid oid);
CREATE VIEW public.runtime_oid_size AS
SELECT pg_catalog.pg_relation_size(relid::regclass) AS bytes FROM public.runtime_relation_oid;
DROP TABLE public.implicit_oid_source CASCADE;
