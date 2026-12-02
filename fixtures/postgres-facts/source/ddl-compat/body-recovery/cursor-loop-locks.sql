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
