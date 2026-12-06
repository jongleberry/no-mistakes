DO $$ BEGIN LOOP IF pg_try_advisory_lock(1) THEN EXIT; END IF; EXIT; END LOOP; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT pg_sleep(1); END $$;
DO $$ BEGIN IF 1 BETWEEN SYMMETRIC 2 AND length(set_config('work_mem','8MB',false)) THEN NULL; END IF; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1; MOVE ABSOLUTE pg_try_advisory_lock(1)::int FROM c; END $$;
DO $$ BEGIN PERFORM (SELECT abs(-1)); END $$;
DO $$ BEGIN RETURN; END $$;
DO $$ BEGIN RETURN 1; END $$;
DO $$ BEGIN RETURN NEXT; END $$;
