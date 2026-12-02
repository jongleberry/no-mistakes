CREATE FUNCTION qualified_parameter(q text) RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  q := 'CREATE TABLE stale_value (id integer)';
  qualified_parameter.
    q := 'CREATE TABLE qualified_value (id integer)';
  EXECUTE q;
  q := 'CREATE TABLE stale_shadowed (id integer)';
  DECLARE
    q text := 'SELECT 1';
  BEGIN
    qualified_parameter.q := 'CREATE TABLE qualified_shadowed (id integer)';
  END;
  EXECUTE q;
  q := 'CREATE TABLE subsequent_value (id integer)';
  EXECUTE q;
END;
$$;
