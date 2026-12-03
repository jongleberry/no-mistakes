CREATE FUNCTION public.drop_character(character) RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.drop_character_array(character[]) RETURNS integer LANGUAGE sql RETURN 1;
DROP FUNCTION public.drop_character(bpchar);
DROP FUNCTION public.drop_character_array(bpchar[]);

CREATE SCHEMA character_shadow;
CREATE TYPE character_shadow.bpchar AS ENUM ('shadowed');
SET search_path = character_shadow, pg_catalog;
CREATE FUNCTION public.keep_character(character) RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.keep_character(bpchar) RETURNS integer LANGUAGE sql RETURN 2;
DROP FUNCTION public.keep_character(bpchar);
