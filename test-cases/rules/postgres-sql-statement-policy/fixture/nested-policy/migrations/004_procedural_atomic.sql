DO $body$
BEGIN
    CREATE PROCEDURE revise_job() LANGUAGE SQL
    BEGIN ATOMIC
        ALTER TABLE jobs ADD COLUMN leased boolean;
        ABORT;
    END;
END;
$body$;
