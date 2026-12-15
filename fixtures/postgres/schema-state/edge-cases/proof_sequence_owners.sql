CREATE SCHEMA app;
SET search_path TO app, public;
CREATE TABLE public.first_owner (id integer);
CREATE TABLE public.second_owner (id integer);
CREATE TABLE public.lookup (id integer);
CREATE SEQUENCE public.owned_seq OWNED BY public.first_owner.id;
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.owned_seq;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS owned_seq;
CREATE SEQUENCE IF NOT EXISTS public.owned_seq OWNED BY public.second_owner.id;
DROP TABLE public.first_owner;
DROP TABLE public.second_owner;
CREATE UNIQUE INDEX IF NOT EXISTS owned_seq ON public.lookup (id);
