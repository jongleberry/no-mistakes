CREATE SCHEMA app;
CREATE FUNCTION app.legacy() RETURNS integer LANGUAGE sql RETURN 1;
DO $$
DECLARE call integer;
BEGIN
  EXECUTE 'DROP ROUTINE app.legacy() CASCADE';
  call := 1;
  ROLLBACK;
END
$$;
