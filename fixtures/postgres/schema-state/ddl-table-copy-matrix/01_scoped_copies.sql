CREATE SCHEMA IF NOT EXISTS source_a;
CREATE SCHEMA source_b;
CREATE TABLE source_a.template (from_a integer DEFAULT 1);
CREATE TABLE source_b.template (from_b text DEFAULT 'b' UNIQUE);
COMMENT ON COLUMN source_b.template.from_b IS 'Qualified source';
CREATE TABLE source_b.managed_template (wrong_source integer);
SET search_path TO source_a, public;

CREATE TABLE public.bare_copy (LIKE template INCLUDING DEFAULTS);
CREATE TABLE public.qualified_copy (
    LIKE source_b.template INCLUDING ALL EXCLUDING ALL INCLUDING DEFAULTS
        INCLUDING COMMENTS INCLUDING STORAGE INCLUDING COMPRESSION INCLUDING STATISTICS
);
-- The first path entry contains these managed objects outside the migration stream.
CREATE TABLE public.unobserved_copy (LIKE managed_template INCLUDING CONSTRAINTS);
CREATE TABLE public.unobserved_parent () INHERITS (source_a.managed_parent);

CREATE TABLE public.query_template AS SELECT 4 AS derived;
CREATE TABLE public.from_query (extra text, LIKE query_template);
CREATE TABLE public.from_query_parent (extra text) INHERITS (query_template);
