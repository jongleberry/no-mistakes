DO $$
DECLARE
    sample_cursor refcursor;
BEGIN
    IF true THEN
        CREATE INDEX sample_records_id_idx ON sample_records (sample_id);
    END IF;
    OPEN sample_cursor FOR SELECT sample_id FROM sample_records;
END $$;
