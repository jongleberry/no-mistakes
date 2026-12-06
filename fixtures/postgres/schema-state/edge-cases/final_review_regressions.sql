CREATE SCHEMA app;
SET search_path = pg_temp, app, public;
CREATE TABLE non_temp_in_app (id integer PRIMARY KEY);
SET search_path = pg_temp;
CREATE TABLE non_temp_fallback (id integer PRIMARY KEY);
RESET search_path;
DO $$
BEGIN
    SET LOCAL search_path = app;
    CREATE TABLE rolled_back_in_do (id integer PRIMARY KEY);
    ROLLBACK;
END $$;
CREATE TABLE after_do_rollback (id integer PRIMARY KEY);
