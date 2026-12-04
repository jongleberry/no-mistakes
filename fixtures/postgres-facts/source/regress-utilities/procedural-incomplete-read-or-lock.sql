DO $$ BEGIN PERFORM FROM accounts; END $$;
DO $$ BEGIN FOR r IN SELECT pg_advisory_xact_lock(42) LOOP NULL; END LOOP; END $$;
DO $$ BEGIN EXECUTE format('SELECT * FROM %I', table_name); END $$;
DO $$ BEGIN RETURN 1 +; END $$;
DO $$ BEGIN EXIT; END $$;
DO $$ BEGIN RAISE NOTICE '% %', 1; END $$;
