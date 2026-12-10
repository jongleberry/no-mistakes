CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.subscribers (id integer PRIMARY KEY, email text);
CREATE UNIQUE INDEX subscribers_email_uidx ON public.subscribers (email);

DO $$ BEGIN
  IF current_setting('migration.drop_email_index', true) = 'on' THEN
    DROP INDEX subscribers_email_uidx;
  END IF;
END $$;
