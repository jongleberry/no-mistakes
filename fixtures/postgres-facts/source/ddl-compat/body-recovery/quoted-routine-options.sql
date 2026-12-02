CREATE FUNCTION malformed_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ "LEAKPROOF";

CREATE FUNCTION supported_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ SUPPORT pg_catalog.varchar_support;
