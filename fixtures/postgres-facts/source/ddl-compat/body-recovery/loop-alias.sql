DO $$BEGIN ASSERT EXISTS (SELECT 1 loop FROM events); PERFORM abs(1); END$$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1 loop FROM events; END $$;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1 loop, pg_sleep(1); END $$;
