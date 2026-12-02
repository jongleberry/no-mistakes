CREATE FUNCTION lock_from_trigger() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
  SELECT id INTO NEW.parent_id FROM links WHERE id = NEW.id FOR UPDATE;
  EXECUTE 'SELECT id FROM links WHERE id = 1 FOR SHARE';
  RETURN NEW;
END;
$body$;

CREATE FUNCTION lock_from_worker() RETURNS void LANGUAGE plpgsql AS $body$
BEGIN
  PERFORM id FROM links WHERE id = 1 FOR SHARE;
END;
$body$;

DO $outer$
BEGIN
  EXECUTE $definition$
    CREATE FUNCTION another_trigger() RETURNS trigger LANGUAGE plpgsql AS $body$
    BEGIN
      SELECT id INTO NEW.parent_id FROM links WHERE id = 2 FOR UPDATE;
      RETURN NEW;
    END;
    $body$;
  $definition$;
END;
$outer$;

CREATE FUNCTION enclosing_trigger() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
  EXECUTE $definition$
    CREATE FUNCTION nested_trigger() RETURNS trigger LANGUAGE plpgsql AS $inner$
    BEGIN
      SELECT id INTO NEW.parent_id FROM links WHERE id = 3 FOR UPDATE;
      RETURN NEW;
    END;
    $inner$;
  $definition$;
  RETURN NEW;
END;
$body$;

CREATE FUNCTION locking_trigger_default_cost() RETURNS trigger LANGUAGE plpgsql AS $body$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$body$;

CREATE FUNCTION locking_trigger_explicit_cost() RETURNS trigger LANGUAGE plpgsql COST 100 AS $body$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$body$;

CREATE FUNCTION locking_trigger_assignment() RETURNS trigger LANGUAGE plpgsql AS $body$
DECLARE locked_id integer;
BEGIN
  locked_id := (SELECT id FROM links WHERE id = NEW.id FOR NO KEY UPDATE);
  RETURN NEW;
END;
$body$;

CREATE PROCEDURE explicit_cost_procedure() LANGUAGE plpgsql AS $body$
BEGIN
  PERFORM id FROM links FOR SHARE;
END;
$body$;

CREATE FUNCTION locking_trigger_trailing_cost() RETURNS trigger AS $body$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$body$ LANGUAGE plpgsql COST 200;

CREATE FUNCTION malformed_trigger_cost() RETURNS trigger LANGUAGE plpgsql COST unknown AS $body$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$body$;

CREATE FUNCTION locking_trigger_procedural_values() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  first_lock bigint DEFAULT (SELECT id FROM links WHERE id = NEW.id FOR SHARE);
BEGIN
  first_lock := (SELECT id FROM links WHERE id = NEW.id FOR UPDATE);
  IF NEW.id IS NOT NULL THEN
    NEW.parent_id := (SELECT id FROM links WHERE id = NEW.id FOR UPDATE);
  END IF;
  RETURN NEW;
END;
$$;
CREATE TRIGGER locking_trigger_procedural_values BEFORE UPDATE ON links
FOR EACH ROW EXECUTE FUNCTION locking_trigger_procedural_values();

CREATE FUNCTION locking_trigger_concatenated() RETURNS trigger LANGUAGE plpgsql AS
'BEGIN
'
'PERFORM id FROM links WHERE id = NEW.id FOR UPDATE; RETURN NEW; END;';

CREATE FUNCTION locking_trigger_external_security() RETURNS trigger
LANGUAGE plpgsql EXTERNAL SECURITY DEFINER AS $$
BEGIN
  WHILE EXISTS (SELECT id FROM links WHERE id = NEW.id FOR SHARE) LOOP
    EXIT;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_branch_values() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  first_lock bigint;
BEGIN
  IF NEW.id IS NULL THEN
    first_lock := 0;
  ELSIF EXISTS (SELECT id FROM links WHERE id = NEW.id FOR SHARE) THEN
    first_lock := NEW.id;
  ELSE
    first_lock := (SELECT id FROM links WHERE id = NEW.id FOR UPDATE);
  END IF;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_notice() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RAISE NOTICE '% %', NEW.id,
    (SELECT id FROM links WHERE id = NEW.id FOR UPDATE);
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_case() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  CASE WHEN EXISTS (SELECT id FROM links WHERE id = NEW.id FOR UPDATE) THEN
    NULL;
  WHEN EXISTS (SELECT id FROM links WHERE id = NEW.id FOR SHARE) THEN
    NULL;
  ELSE
    NULL;
  END CASE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_simple_case() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  first_lock bigint;
  second_lock bigint := (SELECT id FROM links WHERE id = NEW.id FOR UPDATE);
BEGIN
  CASE (SELECT id FROM links WHERE id = NEW.id FOR SHARE)
  WHEN 1 THEN
    RAISE NOTICE 'one row';
  ELSE
    RAISE NOTICE '%', second_lock;
  END CASE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_unicode() RETURNS trigger LANGUAGE plpgsql
AS U&'BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR !0055PDATE;
  RETURN NEW;
END;'
UESCAPE '!';

CREATE FUNCTION locking_trigger_loop_conditions() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  <<work>>
  LOOP
    EXIT work WHEN EXISTS (SELECT id FROM links WHERE id = NEW.id FOR UPDATE);
    CONTINUE work WHEN EXISTS (SELECT id FROM links WHERE id = NEW.id FOR SHARE);
  END LOOP work;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_not_leakproof() RETURNS trigger LANGUAGE plpgsql NOT LEAKPROOF AS $$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR UPDATE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_leakproof() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM links WHERE id = NEW.id FOR SHARE;
  RETURN NEW;
END;
$$ LEAKPROOF;

CREATE FUNCTION locking_trigger_foreach_array() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  value bigint;
BEGIN
  FOREACH value IN ARRAY ARRAY[(SELECT id FROM links WHERE id = NEW.id FOR UPDATE)] LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_else_if() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  first_lock bigint := (SELECT id FROM links WHERE id = NEW.id FOR KEY SHARE);
  second_lock bigint := (SELECT id FROM links WHERE id = NEW.id FOR NO KEY UPDATE);
BEGIN
  IF NEW.id IS NULL THEN
    NULL;
  ELSEIF EXISTS (SELECT id FROM links WHERE id = NEW.id FOR SHARE) THEN
    NULL;
  END IF;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_integer_for() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  FOR i IN REVERSE
    (SELECT id FROM links WHERE id = NEW.id FOR UPDATE)
    ..
    (SELECT id FROM links WHERE id = NEW.id FOR SHARE)
    BY (SELECT id FROM links WHERE id = NEW.id FOR UPDATE)
  LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION locking_trigger_cursor_column_and_dollar_raise() RETURNS trigger LANGUAGE plpgsql AS $fn$
DECLARE
  n integer := (SELECT j.cursor FROM jobs j WHERE j.id = NEW.id FOR UPDATE);
BEGIN
  RAISE NOTICE $$job %$$, (SELECT id FROM jobs WHERE id = NEW.id FOR UPDATE);
  RETURN NEW;
END;
$fn$;
