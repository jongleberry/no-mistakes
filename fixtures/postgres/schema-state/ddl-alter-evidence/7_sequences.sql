CREATE SCHEMA sequence_evidence;
SET search_path TO sequence_evidence;
CREATE TABLE owner_table (id integer);
CREATE SEQUENCE first_seq;
ALTER SEQUENCE first_seq OWNED BY owner_table.id;
CREATE SEQUENCE IF NOT EXISTS first_seq;
ALTER SEQUENCE IF EXISTS absent_seq OWNED BY owner_table.id;
CREATE SEQUENCE scope_seq;

SELECT pg_catalog.set_config('search_path', coalesce(current_setting('schema_fixture.sequence_search_path', true), 'sequence_evidence'), false);
ALTER SEQUENCE sequence_evidence.scope_seq OWNED BY owner_table.id;
CREATE SEQUENCE sequence_evidence.unresolved_seq OWNED BY owner_table.id;
CREATE SEQUENCE sequence_evidence.resolved_seq OWNED BY sequence_evidence.owner_table.id;

RESET search_path;
CREATE SEQUENCE public.shadowed_seq;
CREATE TEMP SEQUENCE shadowed_seq;
DROP SEQUENCE shadowed_seq;
