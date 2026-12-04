CREATE TABLE retired (id integer);
DROP TABLE retired;
CREATE TABLE rebuilt (old_id integer);
DROP TABLE rebuilt;
CREATE TABLE rebuilt (new_id integer);
CREATE TEMP TABLE ephemeral (id integer);
DROP TABLE ephemeral;
DROP TABLE IF EXISTS public.legacy_accounts;
