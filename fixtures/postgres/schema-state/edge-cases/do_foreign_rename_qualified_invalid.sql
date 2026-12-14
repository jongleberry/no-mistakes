CREATE EXTENSION postgres_fdw;
CREATE SERVER remote_srv FOREIGN DATA WRAPPER postgres_fdw;
CREATE FOREIGN TABLE public.events_old (id integer) SERVER remote_srv;

DO $$
BEGIN
  ALTER FOREIGN TABLE public.events_old RENAME TO archive.events_old;
END;
$$;
