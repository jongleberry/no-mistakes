CREATE TABLE public.affected_trigger (id integer);
CREATE FUNCTION public.affected_trigger_fn() RETURNS trigger LANGUAGE plpgsql
AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER affected_trigger BEFORE INSERT ON public.affected_trigger
FOR EACH ROW EXECUTE FUNCTION public.affected_trigger_fn();

CREATE TYPE public.no_dependents AS ENUM ('only');
DROP TYPE public.no_dependents RESTRICT;

CREATE TYPE public.rename_when_known AS ENUM ('first');
CREATE TYPE public.rename_after_move AS ENUM ('current', 'replacement');
DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'ALTER TYPE public.rename_when_known ADD VALUE ''intermediate''';
        EXECUTE 'ALTER TYPE public.rename_after_move RENAME VALUE ''replacement'' TO ''available''';
    END IF;
END
$$;
ALTER TYPE public.rename_when_known RENAME VALUE 'intermediate' TO 'final';
ALTER TYPE public.rename_after_move RENAME VALUE 'current' TO 'replacement';

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
DROP FUNCTION affected_trigger_fn() CASCADE;

RESET search_path;
CREATE SCHEMA alternate_routines;
CREATE TYPE public.conditional_path_labels AS ENUM ('old');
CREATE TYPE alternate_routines.conditional_path_labels AS ENUM ('old');
BEGIN;
DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'SET LOCAL search_path TO alternate_routines, public';
    END IF;
END
$$;
ALTER TYPE conditional_path_labels RENAME VALUE 'old' TO 'new';
COMMIT;
CREATE TYPE later_visible_labels AS ENUM ('known');
