CREATE FUNCTION return_value() RETURNS integer LANGUAGE plpgsql AS $$ BEGIN RETURN 42; END; $$;
CREATE FUNCTION return_next_value() RETURNS SETOF integer LANGUAGE plpgsql AS $$ BEGIN RETURN NEXT 42; END; $$;
CREATE FUNCTION return_next_out(OUT item integer) RETURNS SETOF integer LANGUAGE plpgsql AS $$ BEGIN item := 42; RETURN NEXT; END; $$;
CREATE FUNCTION return_incomplete() RETURNS integer LANGUAGE plpgsql AS $$ BEGIN RETURN 42 +; END; $$;
CREATE FUNCTION return_next_incomplete() RETURNS SETOF integer LANGUAGE plpgsql AS $$ BEGIN RETURN NEXT 42 +; END; $$;
