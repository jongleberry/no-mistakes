CREATE FUNCTION copy_users() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM users; -- no-mistakes-disable-line postgres-no-offset: no longer needed
END
$$;
