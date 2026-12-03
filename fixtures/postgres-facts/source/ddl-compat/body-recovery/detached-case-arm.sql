DO $$ DECLARE DECLARE
BEGIN
    CASE 2
        WHEN 1 THEN NULL;
        WHEN 2, 3 THEN LOOP
            PERFORM abs(2);
            EXIT;
        END LOOP;
    END CASE;
END
$$;
SELECT abs(4);
