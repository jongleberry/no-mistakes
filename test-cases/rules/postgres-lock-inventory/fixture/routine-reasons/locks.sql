CREATE FUNCTION take_job() RETURNS void LANGUAGE sql AS $$
  -- deadlock-safe: category: ux
  SELECT id FROM jobs FOR UPDATE;
$$;
-- deadlock-safe: category: ux
CREATE FUNCTION other_job() RETURNS void LANGUAGE sql AS $$
  SELECT id FROM jobs FOR SHARE;
$$;
CREATE FUNCTION via_helper() RETURNS void LANGUAGE sql AS $$
  SELECT reserve_job(1);
$$;
CREATE FUNCTION unrelated() RETURNS void LANGUAGE sql AS $$ SELECT lower('X'); $$;
