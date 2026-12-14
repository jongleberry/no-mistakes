CREATE TABLE public.p (id integer PRIMARY KEY);
CREATE DOMAIN public.child_id AS integer;
CREATE DOMAIN public.child_id_sub AS public.child_id;
CREATE DOMAIN public.p_dom AS public.p;

CREATE TABLE public.c (
  id integer PRIMARY KEY,
  pid integer REFERENCES public.p (id)
);
CREATE TABLE public.c_dom_pk (
  id public.child_id_sub PRIMARY KEY,
  pid integer REFERENCES public.p (id)
);
CREATE TABLE public.c_row_dom_pk (
  payload public.p_dom PRIMARY KEY,
  pid integer REFERENCES public.p (id)
);
CREATE TABLE public.c_row_pk (
  payload public.p PRIMARY KEY,
  pid integer REFERENCES public.p (id)
);
CREATE TABLE public.unrelated (id integer PRIMARY KEY);

DO $$
BEGIN
  DROP TABLE public.p CASCADE;
  IF current_setting('x.rollback', true) = 'yes' THEN
    ROLLBACK;
  END IF;
END;
$$;

CREATE TABLE public.p_restrict (id integer PRIMARY KEY);
CREATE TABLE public.c_restrict (
  id integer PRIMARY KEY,
  pid integer REFERENCES public.p_restrict (id)
);

DO $$
BEGIN
  DROP TABLE public.p_restrict;
  IF current_setting('x.rollback', true) = 'yes' THEN
    ROLLBACK;
  END IF;
END;
$$;

CREATE TABLE public.date (id integer PRIMARY KEY);
CREATE TABLE public.events_builtin_date (
  id date PRIMARY KEY,
  happened_on date,
  pid integer REFERENCES public.date (id)
);
CREATE TABLE public.events_plain_date (
  id integer PRIMARY KEY,
  happened_on date
);
CREATE TABLE public.events_row_date (
  id integer PRIMARY KEY,
  payload public.date
);

DO $$
BEGIN
  DROP TABLE public.date CASCADE;
  IF current_setting('x.rollback', true) = 'yes' THEN
    ROLLBACK;
  END IF;
END;
$$;
