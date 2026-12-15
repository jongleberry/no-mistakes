CREATE TABLE public.direct (id integer);
DO $$ <<work>> BEGIN
  EXIT work WHEN current_setting('app.stop', true) = 'yes';
  DROP TABLE public.direct;
END work $$;
CREATE TABLE IF NOT EXISTS public.direct (id integer PRIMARY KEY);
CREATE TABLE public.executed (id integer);
DO $$ <<work>> BEGIN
  EXIT work WHEN current_setting('app.stop', true) = 'yes';
  EXECUTE 'DROP TABLE public.executed';
END work $$;
CREATE TABLE IF NOT EXISTS public.executed (id integer PRIMARY KEY);
