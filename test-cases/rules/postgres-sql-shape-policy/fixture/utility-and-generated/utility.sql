VACUUM (ANALYZE) events;
DO $block$
BEGIN
  PERFORM 1;
  PERFORM pg_sleep(1);
END
$block$;
SET LOCAL work_mem = '2MB';
SET CONSTRAINTS ALL DEFERRED;
SELECT pg_sleep(2);
