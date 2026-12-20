-- no-mistakes-disable-next-line postgres-lock-inventory: Existing unresolved routine.
CREATE FUNCTION app.reserve_job() RETURNS bigint LANGUAGE plpgsql AS $$
    BEGIN EXECUTE format('SELECT %I FROM jobs', 'id'); END;
$$;
SELECT id FROM orders;
SELECT FROM ???;
