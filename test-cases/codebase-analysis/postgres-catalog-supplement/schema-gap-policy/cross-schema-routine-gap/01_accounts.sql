CREATE TABLE accounts (id bigint NOT NULL);
CREATE FUNCTION audit.f() RETURNS integer LANGUAGE sql RETURN 1;
DO $migration$
BEGIN
    IF current_setting('app.replace_routine', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION audit.f() RETURNS integer LANGUAGE sql RETURN 1 + 2';
    END IF;
END
$migration$;
