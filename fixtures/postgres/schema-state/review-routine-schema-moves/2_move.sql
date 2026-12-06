ALTER FUNCTION public.moved_to_schema() SET SCHEMA moved_routines;
DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'ALTER FUNCTION public.maybe_moved_to_schema(integer) SET SCHEMA moved_routines';
    END IF;
END
$$;
