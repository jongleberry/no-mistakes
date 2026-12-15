CREATE SCHEMA early;
CREATE TABLE public.status (id int);
CREATE TYPE public.token AS (value int);
CREATE FUNCTION early.f(public.status, token) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION early.f(integer, token) RETURNS integer LANGUAGE sql AS $$ SELECT 3 $$;
CREATE TABLE early.status (id int);
SET search_path TO early, public;
DO $$ BEGIN
  IF current_setting('migration.drop_table', true) = 'on' THEN
    EXECUTE 'DROP TABLE early.status CASCADE';
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('migration.replace', true) = 'on' THEN
    EXECUTE 'CREATE OR REPLACE FUNCTION f(status, token) RETURNS integer LANGUAGE sql AS $body$ SELECT 2 $body$';
  END IF;
END $$;
