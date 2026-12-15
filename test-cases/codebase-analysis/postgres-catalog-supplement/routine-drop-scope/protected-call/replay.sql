CREATE SCHEMA app;
CREATE FUNCTION app.legacy() RETURNS integer LANGUAGE sql RETURN 1;
DO $$
BEGIN
  EXECUTE 'DROP ROUTINE app.legacy() CASCADE';
  FOR i IN 1..1 LOOP
    BEGIN CALL external_tx.finish_tx();
    EXCEPTION WHEN invalid_transaction_termination THEN NULL; END;
  END LOOP;
  ROLLBACK;
END
$$;
