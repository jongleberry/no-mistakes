DO $$ BEGIN NULL; RAISE '%'; END $$;
DO $$ BEGIN NULL; RAISE '%', 1; END $$;
DO $$ BEGIN NULL; RAISE 'secret_format %'; END $$;
