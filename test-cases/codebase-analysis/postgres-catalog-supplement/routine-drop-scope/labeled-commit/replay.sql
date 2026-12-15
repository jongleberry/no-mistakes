CREATE SCHEMA app;
CREATE FUNCTION app.legacy() RETURNS integer LANGUAGE sql RETURN 1;
DO $$
BEGIN
  EXECUTE 'DROP ROUTINE app.legacy() CASCADE';
  <<commit_block>> BEGIN COMMIT; END commit_block;
  ROLLBACK;
END
$$;
