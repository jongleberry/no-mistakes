VACUUM events;
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT id FROM events; END $$;
DO $$ BEGIN NULL; END $$;
