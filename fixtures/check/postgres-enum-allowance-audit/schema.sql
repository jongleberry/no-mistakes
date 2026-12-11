CREATE TYPE public.job_status AS ENUM ('queued');

CREATE TABLE public.accounts_2026 (
    id uuid PRIMARY KEY,
    display_name text,
    external_value external_payload
);

DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'ALTER TYPE public.job_status ADD VALUE ''running''';
    END IF;
END
$$;
