CREATE TABLE accounts (id bigint);
CREATE UNIQUE INDEX accounts_expression ON accounts ((id + 1));
ALTER INDEX accounts_expression ALTER COLUMN 1 SET STATISTICS -1;
CREATE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1;
DO $migration$
BEGIN
    IF current_setting('app.replace_routine', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1 + 2';
    END IF;
END
$migration$;
DROP TABLE accounts;
