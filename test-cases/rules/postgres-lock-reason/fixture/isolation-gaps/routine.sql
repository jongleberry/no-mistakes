SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
-- lock-reason: category: ux; prevents: duplicate claims; writer: job retry
CREATE FUNCTION claim_job() RETURNS void LANGUAGE plpgsql AS $body$
BEGIN
  PERFORM pg_catalog.pg_advisory_xact_lock(1);
END;
$body$;

BEGIN ISOLATION LEVEL SERIALIZABLE;
SELECT claim_job();
COMMIT;
