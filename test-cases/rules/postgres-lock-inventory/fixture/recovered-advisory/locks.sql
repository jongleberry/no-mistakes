DO $$ BEGIN PERFORM pg_catalog.pg_advisory_xact_lock(42); END $$;
DO $$ BEGIN RAISE NOTICE '%', pg_advisory_xact_lock(43); END $$;
DO $$ DECLARE acquired boolean; BEGIN acquired := pg_try_advisory_xact_lock(44); END $$;
SELECT pg_advisory_xact_lock(45);
DO $$ BEGIN PERFORM application.pg_advisory_xact_lock(46); END $$;
DO $$ BEGIN FOR i IN 1..pg_advisory_xact_lock(47) LOOP NULL; END LOOP; END $$;
DO $$ DECLARE c CURSOR (acquired boolean) FOR SELECT acquired; BEGIN OPEN c(pg_try_advisory_xact_lock(49)); END $$;
