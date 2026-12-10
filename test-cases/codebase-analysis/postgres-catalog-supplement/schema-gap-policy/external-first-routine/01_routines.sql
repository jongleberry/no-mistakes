CREATE TABLE accounts (id bigint NOT NULL);
DO $migration$
BEGIN
    IF current_setting('app.create_routine', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION audit.f() RETURNS integer LANGUAGE sql RETURN 1';
    END IF;
END
$migration$;
