CREATE EXTENSION postgres_fdw;
CREATE SERVER remote_srv FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE public.events (score int) SERVER remote_srv;

DO $$
BEGIN
  ALTER FOREIGN TABLE public.events RENAME TO events_archive;
END;
$$;

CREATE TABLE public.events (score int);
INSERT INTO public.events (score) VALUES (1);
ALTER TABLE public.events DROP COLUMN score, ADD COLUMN score int GENERATED ALWAYS AS (1) STORED;
