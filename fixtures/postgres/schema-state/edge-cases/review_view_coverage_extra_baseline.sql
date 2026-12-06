CREATE TABLE public.coverage_untracked_source (value integer);
CREATE SCHEMA coverage_outside;
CREATE TYPE coverage_outside.same_label AS ENUM ('external');
CREATE FUNCTION coverage_outside.qualified_external(integer) RETURNS integer LANGUAGE SQL RETURN 9;
