CREATE TABLE public.other_parent (id integer PRIMARY KEY);
CREATE TABLE public.c_ext (
  id integer PRIMARY KEY,
  pid integer REFERENCES public.other_parent (id)
);

DO $$
BEGIN
  DROP TABLE public.ext_parent CASCADE;
  IF current_setting('x.rollback', true) = 'yes' THEN
    ROLLBACK;
  END IF;
END;
$$;
