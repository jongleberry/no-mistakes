DO $$ BEGIN LOOP IF pg_try_advisory_lock(1) THEN EXIT; END IF; EXIT; END LOOP; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT pg_sleep(1); END $$;
