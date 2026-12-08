UPDATE public.recreated_after_drop SET g = 1;
DROP TABLE public.recreated_after_drop;
CREATE TABLE IF NOT EXISTS public.recreated_after_drop (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
INSERT INTO public.recreated_after_drop (id, g) VALUES (1, 2);

CREATE TABLE IF NOT EXISTS public.view_target (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.view_target SET g = 1;

INSERT INTO public.guarded_col (id, g) VALUES (1, 2);
ALTER TABLE public.guarded_col ADD COLUMN IF NOT EXISTS g integer GENERATED ALWAYS AS (id + 1) STORED;

CREATE TABLE public.unresolved_alter (id integer);
SET search_path TO "$user", public;
ALTER TABLE unresolved_alter ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;
INSERT INTO public.unresolved_alter (id, g) VALUES (1, 2);
RESET search_path;

CREATE TABLE public.guarded_later (id integer);
SET search_path TO audit, public;
CREATE TABLE IF NOT EXISTS guarded_later (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
SET search_path TO audit;
INSERT INTO guarded_later (id, g) VALUES (1, 2);
RESET search_path;

SET search_path TO public;
SELECT set_config('search_path', 'audit', false);
CREATE TABLE cfg_tbl (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
INSERT INTO audit.cfg_tbl (id, g) VALUES (1, 2);
RESET search_path;

ALTER TABLE public.incarnations ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE public.incarnations ADD COLUMN note integer;
INSERT INTO public.incarnations VALUES (1, 2);
ALTER TABLE public.incarnations DROP COLUMN g;
ALTER TABLE public.incarnations ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;

SET SCHEMA 'audit';
CREATE TABLE schema_tbl (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
INSERT INTO audit.schema_tbl (id, g) VALUES (1, 2);
RESET search_path;

INSERT INTO public.recreated_after_drop WITH s AS (SELECT 1, 2) TABLE s;
INSERT INTO public.recreated_after_drop DEFAULT VALUES;

SET search_path TO audit;
DO $$ BEGIN EXECUTE 'CREATE TABLE do_exec_tbl (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED)'; END $$;
INSERT INTO audit.do_exec_tbl (id, g) VALUES (1, 2);
RESET search_path;
