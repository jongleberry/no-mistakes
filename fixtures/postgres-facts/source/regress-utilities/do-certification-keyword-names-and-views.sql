DO $$ DECLARE lock boolean := false; BEGIN NULL; END $$;
DO $$ BEGIN LOCK TABLE jobs IN SHARE MODE; END $$;
DO $$ DECLARE v int; BEGIN FOR lock IN 1..2 LOOP NULL; END LOOP; END $$;
DO $$ BEGIN NULL; CREATE VIEW v AS SELECT set_config('work_mem', '8MB', false) AS setting; END $$;
DO $$ BEGIN NULL; PERFORM set_config('work_mem', '8MB', false); END $$;
DO $$ BEGIN NULL; EXPLAIN SELECT set_config('work_mem', '8MB', false); END $$;
