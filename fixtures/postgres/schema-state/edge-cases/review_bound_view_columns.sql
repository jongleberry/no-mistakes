CREATE TABLE public.group_alias_input (a integer);
CREATE VIEW public.group_alias_output AS
SELECT a AS c FROM public.group_alias_input GROUP BY c;
ALTER TABLE public.group_alias_input ADD COLUMN c integer;
ALTER TABLE public.group_alias_input DROP COLUMN c CASCADE;

CREATE TABLE public.group_shadow_input (a integer, c integer);
CREATE VIEW public.group_shadow_output AS
SELECT max(a) AS c FROM public.group_shadow_input GROUP BY c;
ALTER TABLE public.group_shadow_input DROP COLUMN c CASCADE;

CREATE TABLE public.cast_row (a integer, b integer);
CREATE VIEW public.cast_row_output AS SELECT NULL::public.cast_row AS record;
CREATE VIEW public.cast_bare_row_output AS SELECT NULL::cast_row AS record;
CREATE VIEW public.cast_integer_output AS SELECT NULL::pg_catalog.int4 AS number;
ALTER TABLE public.cast_row DROP COLUMN b CASCADE;
ALTER TABLE public.cast_row RENAME TO cast_row_renamed;
DROP TABLE public.cast_row_renamed CASCADE;

CREATE SCHEMA cast_first;
CREATE SCHEMA cast_second;
CREATE TYPE cast_first.item AS ENUM ('v');
CREATE TABLE cast_second.item (a integer);
SET search_path = cast_first, cast_second, public;
CREATE VIEW public.cast_enum_output AS SELECT NULL::item AS value;
DROP TABLE cast_second.item CASCADE;
SET search_path = public;

CREATE TABLE public.group_set_input (a integer);
CREATE VIEW public.group_set_output AS
SELECT a AS c FROM public.group_set_input GROUP BY GROUPING SETS ((c), ());
ALTER TABLE public.group_set_input ADD COLUMN c integer;
ALTER TABLE public.group_set_input DROP COLUMN c CASCADE;

CREATE TABLE public.distinct_key_input (a integer);
CREATE VIEW public.distinct_key_output AS
SELECT DISTINCT ON (c) a AS c FROM public.distinct_key_input;
ALTER TABLE public.distinct_key_input ADD COLUMN c integer;
ALTER TABLE public.distinct_key_input DROP COLUMN c CASCADE;
