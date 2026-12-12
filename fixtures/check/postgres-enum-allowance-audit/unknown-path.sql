CREATE TABLE public.jobs (id integer PRIMARY KEY);
SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);

DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'CREATE TYPE job_status AS ENUM (''ready'')';
    END IF;
END
$$;
