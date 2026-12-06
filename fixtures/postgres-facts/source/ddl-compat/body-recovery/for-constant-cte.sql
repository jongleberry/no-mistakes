DO $$ DECLARE item record; BEGIN
    FOR item IN WITH rows(id) AS (VALUES (1)) SELECT id FROM rows LOOP
        PERFORM abs(1);
    END LOOP;
END $$;
DO $$ DECLARE item record; BEGIN
    FOR item IN WITH rows(id) AS (SELECT id FROM topics) SELECT id FROM rows LOOP
        PERFORM abs(1);
    END LOOP;
END $$;
