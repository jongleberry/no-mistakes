DO $$ BEGIN PERFORM pg_sleep(id) FROM events; END $$;
