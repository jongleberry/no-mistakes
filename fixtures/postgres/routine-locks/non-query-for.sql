CREATE FUNCTION setup_policy() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  NULL;
  CREATE POLICY writable ON accounts FOR UPDATE USING (true);
END $$;

CREATE FUNCTION loop_var_clean() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  FOR update IN 1..3 LOOP
    NULL;
  END LOOP;
  FOR update, extra IN SELECT 1, 2 LOOP
    NULL;
  END LOOP;
END $$;

CREATE FUNCTION loop_var_with_lock() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  FOR update IN 1..3 LOOP
    PERFORM id FROM jobs FOR UPDATE;
  END LOOP;
END $$;

CREATE FUNCTION loop_var_with_gap() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  FOR update IN 1..3 LOOP
    ASSERT EXISTS (SELECT id FROM jobs FOR UPDATE);
  END LOOP;
END $$;
