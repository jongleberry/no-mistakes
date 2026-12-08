CREATE TABLE public.audit (id integer PRIMARY KEY);
CREATE INDEX ON public.audit ((id + 1));
DROP TABLE IF EXISTS public.missing;

DO $$
BEGIN
    IF current_setting('app.migrate', true) = 'on' THEN
        ALTER TABLE IF EXISTS public.missing RENAME TO jobs;
    END IF;
END
$$;

CREATE TABLE IF NOT EXISTS public.jobs (id integer PRIMARY KEY);
