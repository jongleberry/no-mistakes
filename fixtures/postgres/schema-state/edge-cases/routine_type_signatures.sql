CREATE FUNCTION public.system_character(pg_catalog."char"[][]) RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.system_bits(pg_catalog.varbit) RETURNS integer LANGUAGE SQL RETURN 2;
CREATE FUNCTION public.system_clock(pg_catalog.time) RETURNS integer LANGUAGE SQL RETURN 3;
CREATE FUNCTION public.system_date_time(pg_catalog.timestamp) RETURNS integer LANGUAGE SQL RETURN 4;
CREATE FUNCTION public.system_number(pg_catalog.int8) RETURNS bigint LANGUAGE SQL RETURN $1;

CREATE VIEW public.wide_integer_expression AS SELECT public.system_number(9223372036854775807) AS n;
CREATE VIEW public.typed_integer_expression AS SELECT public.system_number(bigint '7') AS n;
CREATE VIEW public.current_role_expression AS SELECT CURRENT_USER AS role_name;
DROP FUNCTION public.system_number(bigint) CASCADE;

CREATE TABLE public.variable_bit_example (bits bit varying, note varchar, integer_alias int8);
