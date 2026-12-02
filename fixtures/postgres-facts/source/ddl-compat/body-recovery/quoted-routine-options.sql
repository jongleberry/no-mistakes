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

CREATE FUNCTION placeholder_cost() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ COST $1;

CREATE FUNCTION numeric_cost() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ COST +1;

CREATE FUNCTION invalid_support_name() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ SUPPORT pg_catalog.'varchar_support';

CREATE FUNCTION quoted_support_name() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ SUPPORT "pg_catalog"."varchar_support";
