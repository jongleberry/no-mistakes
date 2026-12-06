DO $$ DECLARE item record; BEGIN
    FOR item IN SELECT * FROM topics LOOP
        PERFORM abs(1);
    END LOOP;
END $$;

DO $$ DECLARE topic_id bigint; BEGIN
    topic_id := (SELECT id FROM topics LIMIT 1);
END $$;

DO $$ BEGIN
    NULL;
    EXECUTE format('SELECT * FROM %I', current_setting('app.table'));
END $$;

SELECT id FROM topics WHERE parent_id IS NOT NULL;
