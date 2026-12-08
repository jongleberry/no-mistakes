CREATE TABLE public.local_tbl (
  id integer PRIMARY KEY
);

ALTER TABLE IF EXISTS public.missing_tbl ADD COLUMN email text;
ALTER TABLE IF EXISTS public.missing_tbl ADD CONSTRAINT missing_email_chk CHECK (email <> '');
