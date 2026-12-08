CREATE TEMP TABLE work (legacy text);
SELECT coalesce(pg_catalog.set_config('search_path', 'public', false), '');
ALTER TABLE work RENAME TO stage;
SET search_path TO public;

DO $$
BEGIN
    IF current_setting('app.migrate', true) = 'on' THEN
        ALTER TABLE IF EXISTS pg_temp.stage RENAME TO final_work;
        ALTER TABLE IF EXISTS absent_unqualified RENAME TO unused_target;
    END IF;
END
$$;

CREATE TEMP TABLE IF NOT EXISTS final_work (id integer);
CREATE TABLE IF NOT EXISTS public.unused_target (id integer PRIMARY KEY);
