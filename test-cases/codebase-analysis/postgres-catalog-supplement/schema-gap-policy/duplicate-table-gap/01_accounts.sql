CREATE TABLE account_archive (LIKE legacy_archive_template INCLUDING ALL);
CREATE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.routine_two() RETURNS integer LANGUAGE sql RETURN 1 + 2;
