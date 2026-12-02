CREATE TABLE procedural_prefix_jobs (id bigint PRIMARY KEY);

CREATE FUNCTION continued_raise() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RAISE NOTICE 'job ' -- continued format
    '%', (SELECT id FROM procedural_prefix_jobs WHERE id = 1 FOR UPDATE);
  RAISE NOTICE 'job %', (SELECT id FROM procedural_prefix_jobs WHERE id = 2 FOR SHARE);
  RETURN NEW;
END;
$$;

CREATE FUNCTION empty_declaration_loop() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
BEGIN
  LOOP
    PERFORM (SELECT id FROM procedural_prefix_jobs WHERE id = 1 FOR UPDATE);
    EXIT;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION nested_block_actions() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  CASE WHEN true THEN
    BEGIN
      PERFORM (SELECT id FROM procedural_prefix_jobs WHERE id = 1 FOR UPDATE);
    END;
  END CASE;
  LOOP
    DECLARE
    BEGIN
      PERFORM (SELECT id FROM procedural_prefix_jobs WHERE id = 2 FOR SHARE);
    END;
    EXIT;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION cursor_and_case_query_actions() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  c refcursor;
  job_id bigint;
BEGIN
  OPEN c FOR EXECUTE 'SELECT $1' USING (SELECT id FROM procedural_prefix_jobs WHERE id = 1 FOR UPDATE);
  FOR job_id IN
    SELECT CASE WHEN id = 1 THEN id ELSE 2 END FROM procedural_prefix_jobs FOR SHARE
  LOOP
    EXIT;
  END LOOP;
  FETCH RELATIVE (SELECT id FROM procedural_prefix_jobs WHERE id = 1 FOR UPDATE) FROM c INTO job_id;
  FOR job_id IN EXECUTE 'SELECT $1' USING (SELECT id FROM procedural_prefix_jobs WHERE id = 2 FOR SHARE)
  LOOP
    EXIT;
  END LOOP;
  RETURN NEW;
END;
$$;

CREATE FUNCTION labeled_case_blocks() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  CASE WHEN NEW.id = 1 THEN
    <<inner_block>>
    BEGIN
      PERFORM (SELECT id FROM procedural_prefix_jobs WHERE id = 1 FOR UPDATE);
    END inner_block;
  ELSE
    <<"inner declaration">>
    DECLARE
    BEGIN
      PERFORM (SELECT id FROM procedural_prefix_jobs WHERE id = 2 FOR SHARE);
    END "inner declaration";
  END CASE;
  RETURN NEW;
END;
$$;
