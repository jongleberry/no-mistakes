-- lock-reason: prevents: a comment hiding dynamic SQL; writer: worker
CREATE FUNCTION reserve_job() RETURNS bigint LANGUAGE plpgsql AS $body$
DECLARE
  job_id bigint;
BEGIN
  EXECUTE format('SELECT id FROM %I FOR UPDATE', 'jobs') INTO job_id;
  RETURN job_id;
END;
$body$;
