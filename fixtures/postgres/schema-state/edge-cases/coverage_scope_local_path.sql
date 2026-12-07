CREATE SCHEMA app;
SET search_path TO app, public;
SET LOCAL search_path TO public;
CREATE TABLE after_local_set (id integer);
SELECT set_config('search_path', 'public' || '', true);
CREATE TABLE after_local_set_config (id integer);

BEGIN;
SET LOCAL search_path TO public;
CREATE TABLE during_transaction (id integer);
COMMIT AND CHAIN;
SET LOCAL search_path TO public;
CREATE TABLE during_chained_transaction (id integer);
COMMIT;
CREATE TABLE after_chained_transaction (id integer);
