CREATE TABLE public.local_tbl (
  id integer PRIMARY KEY,
  name text NOT NULL
);

CREATE INDEX idx_external_a ON public.external_tbl (a);
ALTER TABLE public.external_tbl ADD COLUMN email text NOT NULL;
ALTER TABLE public.external_tbl ADD CONSTRAINT external_email_chk CHECK (email <> '');
ALTER TABLE public.external_tbl ADD COLUMN code text UNIQUE;
ALTER TABLE public.external_tbl ADD CONSTRAINT external_email_uq UNIQUE (email);
