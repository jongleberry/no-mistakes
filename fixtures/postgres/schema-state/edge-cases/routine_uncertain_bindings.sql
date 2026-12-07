CREATE SCHEMA first_routine;
CREATE SCHEMA later_routine;
CREATE FUNCTION first_routine.on_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE FUNCTION later_routine.on_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE FUNCTION public.before_replacement() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.maybe_replaced_caller() RETURNS integer LANGUAGE sql RETURN public.before_replacement();
CREATE FUNCTION public.replaced_transitive() RETURNS integer LANGUAGE sql RETURN public.maybe_replaced_caller();
CREATE TABLE public.writes (id integer);

DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'DROP FUNCTION first_routine.on_write()';
        EXECUTE 'CREATE OR REPLACE FUNCTION public.maybe_replaced_caller() RETURNS integer LANGUAGE sql RETURN 2';
    END IF;
END
$$;
SET search_path TO first_routine, later_routine, public;
CREATE TRIGGER on_write BEFORE INSERT ON public.writes FOR EACH ROW EXECUTE FUNCTION on_write();
DROP FUNCTION public.before_replacement() CASCADE;
