DO $$
DECLARE
    sample_cursor refcursor;
    sample_count integer;
BEGIN
    NULL;
    OPEN sample_cursor FOR SELECT sample_id FROM sample_records;
    SELECT 1 INTO sample_count;
END $$;

DO $$
DECLARE
    lock boolean := false;
BEGIN
    IF lock THEN
        NULL;
    END IF;
END $$;
