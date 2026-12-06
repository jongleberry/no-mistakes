CREATE SCHEMA routine_cascade;
SET search_path TO routine_cascade, pg_catalog;
CREATE TABLE routine_cascade.lookup (id integer);
CREATE FUNCTION routine_cascade.lookup_id() RETURNS integer LANGUAGE sql
RETURN (SELECT id FROM routine_cascade.lookup LIMIT 1);
CREATE FUNCTION routine_cascade.nested_id() RETURNS integer LANGUAGE sql
RETURN routine_cascade.lookup_id();
CREATE FUNCTION routine_cascade.unqualified_id() RETURNS integer LANGUAGE sql
RETURN (SELECT id FROM lookup LIMIT 1);
CREATE FUNCTION routine_cascade.quoted_id() RETURNS integer LANGUAGE sql
AS $$ SELECT id FROM routine_cascade.lookup LIMIT 1 $$;
CREATE TABLE routine_cascade.consumer (
    direct integer DEFAULT routine_cascade.lookup_id(),
    transitive integer DEFAULT routine_cascade.nested_id()
);
CREATE TABLE routine_cascade.uncertain_consumer (
    id integer DEFAULT routine_cascade.unqualified_id()
);
CREATE TABLE routine_cascade.quoted_consumer (
    id integer DEFAULT routine_cascade.quoted_id()
);
ALTER TABLE routine_cascade.lookup RENAME TO renamed_lookup;
DROP TABLE routine_cascade.renamed_lookup CASCADE;
