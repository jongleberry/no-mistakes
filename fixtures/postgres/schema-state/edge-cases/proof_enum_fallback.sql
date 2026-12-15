CREATE SCHEMA app;
CREATE TYPE public.state AS ENUM ('active');
CREATE VIEW public.report AS SELECT NULL::public.state AS state;
SET search_path TO app, public;
DO $$ BEGIN
  IF current_setting('app.domain', true) = 'on' THEN
    CREATE DOMAIN app.state AS text;
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('app.drop', true) = 'on' THEN
    DROP TYPE state CASCADE;
  END IF;
END $$;
