DO $$ BEGIN WHILE EXISTS (SELECT 1 FROM events) LOOP NULL; END LOOP; END $$; -- partial
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT id FROM events; END $$; -- partial
DO $$ DECLARE i integer := (SELECT max(id) FROM events); BEGIN NULL; END $$; -- partial
DO $$ BEGIN ASSERT EXISTS (SELECT 1 FROM events); END $$; -- partial
DO $$ BEGIN RAISE NOTICE '%', (SELECT max(id) FROM events); END $$; -- partial
DO $$ DECLARE c CURSOR FOR SELECT id FROM events; BEGIN OPEN c; END $$; -- partial
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR EXECUTE 'SELECT id FROM events'; END $$; -- partial
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR TABLE events; END $$; -- partial
DO $$ BEGIN ASSERT EXISTS (SELECT 1 UNION ALL TABLE events); END $$; -- partial
DO $$ BEGIN NULL; END $$; -- complete
DO $$ BEGIN WHILE false LOOP NULL; END LOOP; END $$; -- complete
DO $$ DECLARE c refcursor; BEGIN OPEN c FOR SELECT 1; END $$; -- complete
DO $$ DECLARE i integer := (SELECT 1); BEGIN NULL; END $$; -- complete
DO $$ BEGIN ASSERT true; END $$; -- complete
DO $$ BEGIN RAISE NOTICE '%', 1; END $$; -- complete
