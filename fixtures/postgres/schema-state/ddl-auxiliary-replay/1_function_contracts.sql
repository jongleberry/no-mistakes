CREATE SCHEMA routine_example;
SET search_path TO routine_example, public;

CREATE TYPE phase AS ENUM ('queued', 'active');
ALTER TYPE phase ADD VALUE IF NOT EXISTS 'active';
ALTER TYPE phase ADD VALUE 'done' AFTER 'active';
CREATE FUNCTION phase_rows(entries phase[])
RETURNS TABLE (item phase)
LANGUAGE sql AS $$ SELECT unnest(entries) $$;
CREATE FUNCTION phase_value(OUT item phase)
LANGUAGE sql AS $$ SELECT 'queued'::phase $$;
CREATE FUNCTION table_phase()
RETURNS TABLE (item phase, note text)
LANGUAGE sql AS $$ SELECT 'queued'::phase, 'example'::text $$;
COMMENT ON FUNCTION phase_rows(routine_example.phase[]) IS 'Expands an enum array';

CREATE FUNCTION score(input integer) RETURNS integer LANGUAGE sql AS $$ SELECT input $$;
CREATE FUNCTION score(input text) RETURNS text LANGUAGE sql AS $$ SELECT input $$;
COMMENT ON FUNCTION score(integer) IS 'Integer contract';
CREATE OR REPLACE FUNCTION score(input integer)
RETURNS integer LANGUAGE sql AS $$ SELECT input + 1 $$;
CREATE VIEW scored_view AS SELECT score(3) AS item;
CREATE TABLE scored_defaults (id integer DEFAULT routine_example.score(3));

CREATE FUNCTION public.score(input integer) RETURNS integer LANGUAGE sql AS $$ SELECT input $$;
CREATE TABLE different_scores (id integer DEFAULT public.score(3));
CREATE TABLE independent (id integer);
DROP FUNCTION IF EXISTS not_installed(integer) CASCADE;
DROP VIEW IF EXISTS not_installed CASCADE;
DROP TYPE IF EXISTS not_installed CASCADE;
