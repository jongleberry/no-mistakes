DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'DROP TYPE public.view_output_status CASCADE';
    END IF;
END
$$;
