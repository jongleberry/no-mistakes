CREATE SCHEMA first;
CREATE SCHEMA second;
CREATE SCHEMA archive;
DO $$
BEGIN
    IF current_setting('app.flag', true) = 'on' THEN
        EXECUTE 'CREATE VIEW first.v2 AS SELECT 1 AS id';
        EXECUTE 'CREATE VIEW second.v2 AS SELECT 1 AS id';
    END IF;
END;
$$;
SET search_path TO first, second;
ALTER VIEW IF EXISTS v2 SET SCHEMA archive;
