CREATE TEMPORARY VIEW tv AS SELECT 1 AS x;
CREATE TEMP TABLE IF NOT EXISTS tv (id int);
CREATE VIEW v1 AS SELECT 1 AS x;
CREATE VIEW IF NOT EXISTS v1 AS SELECT 1 AS x;
CREATE TABLE IF NOT EXISTS v1 (id int);
ALTER VIEW public.v1 RENAME TO v2;
CREATE TABLE IF NOT EXISTS v1 (id int);
CREATE TABLE IF NOT EXISTS v2 (id int);
ALTER VIEW v2 SET SCHEMA other;
CREATE TABLE IF NOT EXISTS v2 (id int);
CREATE TABLE IF NOT EXISTS other.v2 (id int);
DROP VIEW other.v2;
CREATE TABLE IF NOT EXISTS other.v2 (id int);
DROP VIEW tv;
DROP VIEW IF EXISTS public.missing_v;

CREATE TYPE mood AS ENUM ('sad', 'happy');
CREATE TABLE mood_t (id int, m mood, CONSTRAINT mood_chk CHECK (m <> 'sad'::mood));
ALTER TYPE public.mood RENAME TO feeling;

BEGIN;
SELECT set_config('search_path', 'public', true), set_config('search_path', 'other', true);
COMMIT;
CREATE TABLE after_local_sc (id int);

CREATE TABLE rout_t (id int);
DROP ROUTINE IF EXISTS public.f(integer) CASCADE;

BEGIN;
SELECT set_config('search_path', 'public', true), set_config('search_path', set_config('search_path', 'other', false), true);
COMMIT;
CREATE TABLE after_nested_sc (id int);

CREATE VIEW public.survive_v AS SELECT 1 AS id;
SELECT set_config('search_path', 'public' || '', false);
CREATE VIEW ambig_v AS SELECT 1 AS id;
CREATE TEMP VIEW survive_v AS SELECT 2 AS id;
RESET search_path;
DROP VIEW survive_v;
CREATE TABLE IF NOT EXISTS public.survive_v (id integer);
CREATE TABLE IF NOT EXISTS public.ambig_v (id integer);

CREATE TABLE keep_rout_t (id int);
DROP ROUTINE public.cascade(integer) RESTRICT;
