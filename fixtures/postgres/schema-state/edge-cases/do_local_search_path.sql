CREATE SCHEMA billing;
DO $$
BEGIN
    SET LOCAL search_path = billing;
    CREATE TABLE inside_do (id integer PRIMARY KEY);
END $$;
CREATE TABLE after_do (id integer PRIMARY KEY);

BEGIN;
DO $$
BEGIN
    SET LOCAL search_path = billing;
END $$;
CREATE TABLE inside_tx_after_do (id integer PRIMARY KEY);
COMMIT;
CREATE TABLE after_tx (id integer PRIMARY KEY);
