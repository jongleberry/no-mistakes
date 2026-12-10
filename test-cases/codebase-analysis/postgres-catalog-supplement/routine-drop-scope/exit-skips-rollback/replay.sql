CREATE SCHEMA app;
CREATE FUNCTION app.legacy() RETURNS integer LANGUAGE sql RETURN 1;
DO $$
BEGIN
  <<maintenance>>
  BEGIN
    EXECUTE 'DROP ROUTINE app.legacy() CASCADE';
    EXIT maintenance;
    ROLLBACK;
  END maintenance;
END
$$;
