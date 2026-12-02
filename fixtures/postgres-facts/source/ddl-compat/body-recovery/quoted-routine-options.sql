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

CREATE FUNCTION mixed_body_quote_kinds() RETURNS trigger LANGUAGE plpgsql AS
'BEGIN RETURN NEW; '
$$END;$$;

CREATE FUNCTION escape_body_continuation() RETURNS trigger LANGUAGE plpgsql AS
E'BEGIN\n'
'\x50ERFORM id FROM jobs WHERE id = 1 FOR UPDATE; '
'RETURN NEW; END;';

CREATE FUNCTION unicode_body_continuation() RETURNS trigger LANGUAGE plpgsql AS
U&'BEGIN!000A'
'!0050ERFORM id FROM jobs WHERE id = 1 FOR SHARE; RETURN NEW; END;' UESCAPE '!';

CREATE FUNCTION dollar_then_plain_body() RETURNS trigger LANGUAGE plpgsql AS
$$BEGIN RETURN NEW; $$
'END;';

CREATE FUNCTION repeated_cost() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ COST 1 COST 2;

CREATE FUNCTION repeated_leakproof() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ LEAKPROOF NOT LEAKPROOF;

CREATE FUNCTION distinct_header_options() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END;
$$ COST 2 SUPPORT pg_catalog.varchar_support NOT LEAKPROOF EXTERNAL SECURITY INVOKER;

CREATE FUNCTION block_comment_between_strings() RETURNS trigger LANGUAGE plpgsql AS
'BEGIN '
/* End the first string. */ 'PERFORM id FROM jobs FOR UPDATE; RETURN NEW; END;';

CREATE FUNCTION line_comment_between_strings() RETURNS trigger LANGUAGE plpgsql AS
'BEGIN
' -- /* This starts with a line comment. */
'PERFORM id FROM jobs FOR UPDATE; RETURN NEW; END;';
