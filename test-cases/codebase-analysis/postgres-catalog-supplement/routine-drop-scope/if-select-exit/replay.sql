CREATE SCHEMA app;
CREATE FUNCTION app.legacy() RETURNS integer LANGUAGE sql RETURN 1;
DO $$
BEGIN
  <<maintenance>>
  BEGIN
    EXECUTE 'DROP ROUTINE app.legacy() CASCADE';
    IF EXISTS (SELECT 1) THEN EXIT maintenance; END IF;
    ROLLBACK;
  END maintenance;
END
$$;
