CREATE TABLE public.p (id integer PRIMARY KEY);
CREATE TABLE public.c (
  id integer PRIMARY KEY,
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
