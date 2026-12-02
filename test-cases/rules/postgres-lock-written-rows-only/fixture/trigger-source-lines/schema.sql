CREATE TABLE jobs (id integer PRIMARY KEY);

CREATE FUNCTION lock_jobs() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  PERFORM id FROM jobs WHERE id = 1 FOR UPDATE;
  EXECUTE E'SELECT id FROM jobs WHERE id = 2\nFOR UPDATE;\nSELECT id FROM jobs WHERE id = 3\nFOR SHARE';
  PERFORM id FROM jobs WHERE id = 4 FOR SHARE;
  CASE WHEN NEW.id = 5 THEN
    <<"direct guard">> BEGIN
      PERFORM (SELECT id FROM jobs WHERE id = 5 FOR UPDATE);
    END "direct guard";
  END CASE;
  RETURN NEW;
END;
$$;
