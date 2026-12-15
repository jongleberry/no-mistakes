CREATE SCHEMA app;
SET search_path TO app, public;
CREATE TABLE public.items (id integer);
CREATE SEQUENCE public.item_seq OWNED BY public.items.id;
COMMENT ON SEQUENCE public.item_seq IS 'original';
DO $$ BEGIN
  IF current_setting('app.test', true) = 'on' THEN
    CREATE SEQUENCE app.item_seq;
  END IF;
END $$;
DROP SEQUENCE IF EXISTS item_seq;
CREATE SEQUENCE IF NOT EXISTS public.item_seq;
