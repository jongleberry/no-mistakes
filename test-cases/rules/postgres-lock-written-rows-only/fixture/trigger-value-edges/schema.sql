CREATE FUNCTION trigger_value_edges() RETURNS trigger
LANGUAGE plpgsql SUPPORT pg_catalog.varchar_support AS $$
DECLARE
  c CURSOR (n int) FOR SELECT n;
  ids int[] := ARRAY[0];
  a int;
  b int;
  r record;
BEGIN
  ASSERT (SELECT id FROM jobs FOR UPDATE) = 1,
         (SELECT id::text FROM jobs FOR SHARE);
  RAISE NOTICE '%', (SELECT id FROM jobs FOR UPDATE)
    USING DETAIL = (SELECT id::text FROM jobs FOR SHARE), HINT = 'FOR UPDATE';
  ids[(SELECT id FROM jobs FOR UPDATE)] := 1;
  CASE 1
    WHEN 0, (SELECT id FROM jobs FOR UPDATE) THEN NULL;
    ELSE NULL;
  END CASE;
  FOREACH a, b IN ARRAY ARRAY[(SELECT j FROM jobs AS j FOR UPDATE)] LOOP
    NULL;
  END LOOP;
  OPEN c((SELECT id FROM jobs FOR UPDATE));
  FETCH ABSOLUTE (SELECT id FROM jobs FOR UPDATE) FROM c INTO r;
  MOVE FORWARD (SELECT id FROM jobs FOR UPDATE) FROM c;
  CLOSE c;
  FOR r IN c(n := (SELECT id FROM jobs FOR UPDATE)) LOOP
    NULL;
  END LOOP;
  EXECUTE 'SELECT $1' INTO STRICT a USING (SELECT id FROM jobs FOR UPDATE);
  EXECUTE 'SELECT ' || (SELECT id FROM jobs WHERE id = 1 FOR UPDATE)::text;
  RETURN NEW;
END;
$$;

CREATE FUNCTION ordinary_value_edges() RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  ASSERT (SELECT id FROM jobs FOR UPDATE) = 1, 'ordinary routine';
END;
$$;

CREATE FUNCTION cursor_keyword_aliases() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c SCROLL CURSOR FOR SELECT id FROM jobs;
  job_id integer;
BEGIN
  OPEN c;
  FETCH ABSOLUTE (SELECT id AS case FROM jobs WHERE id = 1 FOR UPDATE) FROM c INTO job_id;
  IF (CASE WHEN (SELECT true AS case FROM jobs WHERE id = 1 FOR UPDATE)
           THEN true ELSE false END) THEN
    NULL;
  END IF;
  FOR job_id IN SELECT id AS case FROM jobs WHERE id = 1 FOR UPDATE LOOP
    NULL;
  END LOOP;
  CLOSE c;
  RETURN NEW;
END;
$$;
