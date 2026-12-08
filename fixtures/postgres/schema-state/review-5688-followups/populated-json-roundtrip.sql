CREATE TYPE public.task_state AS ENUM ('open', 'done');

CREATE FUNCTION public.double_val(x integer) RETURNS integer
LANGUAGE sql IMMUTABLE AS $$ SELECT x * 2 $$;

CREATE TABLE public.tasks (
  id serial PRIMARY KEY,
  state public.task_state NOT NULL DEFAULT 'open'
);

CREATE TABLE public.obsolete (
  id integer PRIMARY KEY
);

DROP TABLE public.obsolete;
