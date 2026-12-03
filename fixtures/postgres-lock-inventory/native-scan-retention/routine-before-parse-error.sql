-- no-mistakes-disable-next-line postgres-lock-inventory: Existing unresolved routine.
CREATE FUNCTION app.reserve_job() RETURNS bigint LANGUAGE SQL AS $$
    SELECT id FROM jobs FOR UPDATE;
$$;
SELECT id FROM orders FOR SHARE;
SELECT FROM ???;
