CREATE FUNCTION cursor_loop_locks() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c refcursor;
  r record;
  slice integer;
BEGIN
  OPEN c FOR SELECT id FROM jobs FOR UPDATE;
  CLOSE c;
  FOR r IN SELECT id FROM jobs FOR UPDATE LOOP
    NULL;
  END LOOP;
  FOR i IN 1..10 + (SELECT id FROM jobs FOR UPDATE) LOOP
    NULL;
  END LOOP;
  FOREACH slice IN ARRAY ARRAY[(SELECT id FROM jobs FOR UPDATE)] LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION foreach_slice_modifier() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  slice_values integer[];
BEGIN
  FOREACH slice_values SLICE 1 IN ARRAY ARRAY[ARRAY[(SELECT id FROM jobs FOR UPDATE)]] LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION cursor_and_assignment_keywords() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c CURSOR(value integer, "select" integer) FOR SELECT value + "select";
  raise integer;
BEGIN
  OPEN c(value := (SELECT id FROM jobs FOR UPDATE), "select" => 0);
  CLOSE c;
  OPEN c(0, "select" := (SELECT id FROM jobs FOR UPDATE));
  CLOSE c;
  raise := (SELECT id FROM jobs FOR UPDATE);
  RAISE NOTICE 'locked %', (SELECT id FROM jobs FOR UPDATE);
  RETURN NEW;
END;
$$;

CREATE FUNCTION cursor_name_keyword() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  value CURSOR(p integer) FOR SELECT p;
  items integer[];
BEGIN
  OPEN value((SELECT id FROM jobs FOR UPDATE));
  CLOSE value;
  FOREACH items SLICE 0x_1 IN ARRAY ARRAY[ARRAY[(SELECT id FROM jobs FOR UPDATE)]] LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION keyword_declaration_initializer() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  dummy integer;
  raise integer := (SELECT id FROM jobs FOR UPDATE);
BEGIN
  RAISE NOTICE 'read %', raise;
  RETURN NEW;
END;
$$;

CREATE FUNCTION qualified_cursor_locks() RETURNS trigger LANGUAGE plpgsql AS $$
<<"cursor block">>
DECLARE
  c SCROLL CURSOR(p integer) FOR SELECT p;
  r record;
BEGIN
  OPEN "cursor block".c((SELECT id FROM jobs FOR UPDATE));
  MOVE ABSOLUTE (SELECT id FROM jobs FOR UPDATE) FROM "cursor block".c;
  CLOSE "cursor block".c;
  FOR r IN "cursor block".c(p := (SELECT id FROM jobs FOR UPDATE)) LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END "cursor block";
$$;

CREATE FUNCTION empty_declarations_and_case() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
BEGIN
  RAISE NOTICE 'locked %', (SELECT id FROM jobs FOR UPDATE);
  RAISE NOTICE 'locked again %', (SELECT id FROM jobs FOR UPDATE);
  CASE WHEN true THEN
    PERFORM (SELECT id FROM jobs FOR UPDATE);
  WHEN false THEN
    PERFORM id FROM jobs FOR UPDATE;
  END CASE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION keyword_labels_and_exception() RETURNS trigger LANGUAGE plpgsql AS $$
<<data>>
BEGIN
  <<next>>
  LOOP
    EXIT next;
  END LOOP next;
  RETURN NEW;
EXCEPTION WHEN unique_violation THEN
  PERFORM (SELECT id FROM jobs FOR UPDATE);
  RETURN NEW;
WHEN OTHERS THEN
  PERFORM id FROM jobs FOR UPDATE;
  RETURN NEW;
END data;
$$;

CREATE FUNCTION nested_case_if_lock() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  CASE WHEN true THEN
    IF true THEN
      PERFORM id FROM jobs FOR UPDATE;
    END IF;
  END CASE;
  RETURN NEW;
END;
$$;

CREATE FUNCTION cursor_loop_and_keyword_labels() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c CURSOR FOR SELECT id FROM jobs;
  r record;
BEGIN
  FOR r IN c LOOP
    PERFORM id FROM jobs FOR UPDATE;
  END LOOP;
  FOR r IN SELECT 1 AS as LOOP
    PERFORM id FROM jobs FOR SHARE;
  END LOOP;
  FOR r IN SELECT * FROM (VALUES (1)) AS v("as") ORDER BY v.as LOOP
    PERFORM id FROM jobs FOR UPDATE;
  END LOOP;
  RETURN NEW;
END;
$$;
