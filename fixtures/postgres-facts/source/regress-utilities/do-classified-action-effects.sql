DO $$ DECLARE sample_cursor CURSOR FOR SELECT sample_id FROM sample_records; BEGIN NULL; END $$;
DO $$ DECLARE sample_cursor refcursor; BEGIN OPEN sample_cursor FOR SELECT 1 FOR UPDATE; END $$;
DO $$ DECLARE sample_count bigint; BEGIN GET DIAGNOSTICS sample_count = ROW_COUNT; END $$;
DO $$ DECLARE sample_cursor refcursor; samples integer[]; BEGIN OPEN sample_cursor FOR SELECT 1; FETCH sample_cursor INTO samples[(SELECT sample_id FROM sample_records LIMIT 1)]; END $$;
DO $$ DECLARE sample_cursor refcursor; samples integer[]; BEGIN OPEN sample_cursor FOR SELECT 1; FETCH sample_cursor INTO samples[abs(-1)]; END $$;
DO $$ DECLARE sample_cursor refcursor; BEGIN OPEN sample_cursor NO SCROLL FOR SELECT 1; END $$;
DO $$ DECLARE sample_cursor refcursor; BEGIN OPEN sample_cursor NO FOR SELECT 1; END $$;
