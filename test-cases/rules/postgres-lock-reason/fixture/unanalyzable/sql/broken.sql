-- lock-reason: prevents: parse error should still be unanalyzable; writer: worker
SELECT FROM ???;

-- lock-reason: prevents: routine body should still be unanalyzable; writer: worker
CREATE FUNCTION reserve_job() RETURNS bigint LANGUAGE plpgsql AS $body$
  BEGIN EXECUTE format('SELECT %I FROM jobs', 'id'); END;
$body$;
