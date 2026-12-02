CREATE FUNCTION cursor_counts() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c CURSOR FOR SELECT id FROM jobs;
BEGIN
  OPEN c;
  MOVE (SELECT id FROM jobs FOR UPDATE) FROM c;
  MOVE TO FROM c;
  MOVE 1 c;
  MOVE ABSOLUTE 1 c;
  MOVE NEXT c;
  MOVE c;
  MOVE 1 FROM c;
  MOVE FORWARD ALL IN c;
  CLOSE c.;
  CLOSE c;
  RETURN NEW;
END;
$$;

CREATE FUNCTION fetch_direction_counts() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c SCROLL CURSOR FOR SELECT id FROM jobs;
  job_id integer;
BEGIN
  OPEN c;
  FETCH NEXT FROM c INTO job_id;
  FETCH ABSOLUTE (SELECT id FROM jobs FOR UPDATE) FROM c INTO job_id;
  FETCH RELATIVE (SELECT id FROM jobs FOR UPDATE) FROM c INTO job_id;
  MOVE FORWARD (SELECT id FROM jobs FOR UPDATE) FROM c;
  MOVE BACKWARD (SELECT id FROM jobs FOR UPDATE) FROM c;
  FETCH 2 FROM c INTO job_id;
  FETCH (SELECT id FROM jobs FOR UPDATE) FROM c INTO job_id;
  FETCH FORWARD (SELECT id FROM jobs FOR UPDATE) FROM c INTO job_id;
  FETCH BACKWARD (SELECT id FROM jobs FOR UPDATE) FROM c INTO job_id;
  FETCH ALL FROM c INTO job_id;
  FETCH FORWARD ALL FROM c INTO job_id;
  FETCH BACKWARD ALL FROM c INTO job_id;
  FETCH c INTO job_id;
  CLOSE c;
  RETURN NEW;
END;
$$;

FETCH 2 FROM c;

CREATE FUNCTION cursor_names_and_directions() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  "next" SCROLL CURSOR FOR SELECT id FROM jobs;
  job_id integer;
BEGIN
  OPEN "next";
  MOVE "next";
  MOVE NEXT FROM "next";
  FETCH "next" INTO job_id;
  MOVE NEXT;
  FETCH ABSOLUTE INTO job_id;
  CLOSE "next";
  RETURN NEW;
END;
$$;

CREATE FUNCTION empty_cursor_arguments() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c CURSOR FOR SELECT id FROM jobs;
BEGIN
  FOR r IN c() LOOP
    NULL;
  END LOOP;
  OPEN c();
  RETURN NEW;
END;
$$;

CREATE FUNCTION multiple_cursor_targets() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c CURSOR FOR SELECT id FROM jobs;
  parameterized CURSOR (n integer) FOR SELECT n;
  a integer;
  b integer;
BEGIN
  FOR a, b IN c LOOP
    NULL;
  END LOOP;
  FOR a, b IN parameterized(1) LOOP
    NULL;
  END LOOP;
  RETURN NEW;
END;
$$;
