CREATE TABLE cursor_type_jobs (id bigint PRIMARY KEY, cursor bigint);

CREATE FUNCTION cursor_keyword_types_and_case_loops() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
  job_id cursor_type_jobs.cursor%TYPE := (SELECT id FROM cursor_type_jobs WHERE id = 1 FOR UPDATE);
  c NO SCROLL CURSOR IS SELECT id FROM cursor_type_jobs;
BEGIN
  CASE WHEN job_id IS NOT NULL THEN
    LOOP
      PERFORM id FROM cursor_type_jobs WHERE id = job_id FOR UPDATE;
      EXIT;
    END LOOP;
  END CASE;
  LOOP
    CASE WHEN job_id IS NOT NULL THEN
      LOOP
        PERFORM id FROM cursor_type_jobs WHERE id = job_id FOR SHARE;
        EXIT;
      END LOOP;
    END CASE;
    EXIT;
  END LOOP;
  RETURN NEW;
END;
$$;
