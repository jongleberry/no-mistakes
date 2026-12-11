CREATE SCHEMA private_schema;
CREATE DOMAIN public.identifier AS text;
CREATE DOMAIN private_schema.identifier AS text;
CREATE DOMAIN public.unused_id AS text;
CREATE DOMAIN private_schema.unused_id AS text;
CREATE DOMAIN public.other_id AS bigint;
CREATE DOMAIN private_schema.other_id AS bigint;
CREATE TABLE public.before_path_change (id public.identifier);
DO $body$
BEGIN
  IF current_setting('replay_test.private_schema', true) = 'on' THEN
    EXECUTE 'SET search_path TO private_schema';
  END IF;
END
$body$;
CREATE DOMAIN public.ambiguous_id AS identifier;
DROP DOMAIN IF EXISTS unused_id;
CREATE TABLE public.before_cascade (id public.identifier, other public.other_id);
DROP DOMAIN IF EXISTS other_id CASCADE;
CREATE TABLE public.after_cascade (id public.identifier, ambiguous public.ambiguous_id);
