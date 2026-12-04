CREATE TABLE before_path_change (id integer);
DO $body$
BEGIN
  IF current_user = 'migration_role' THEN
    EXECUTE 'SET search_path TO private_schema';
  END IF;
END
$body$;
CREATE TABLE maybe_private (id integer);
CREATE TABLE public.definitely_public (id integer);
