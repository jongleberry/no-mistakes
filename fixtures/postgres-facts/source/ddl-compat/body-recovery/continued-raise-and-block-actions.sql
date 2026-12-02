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
