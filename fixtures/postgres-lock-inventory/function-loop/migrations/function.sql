CREATE FUNCTION visit_parts() RETURNS void LANGUAGE plpgsql AS $$
DECLARE
  child record;
BEGIN
  FOR child IN
    SELECT id FROM t
  LOOP
    NULL;
  END LOOP;
  -- lock-reason: prevents: concurrent deletion; writer: item cleanup
  PERFORM id FROM t FOR KEY SHARE;
END; $$;
