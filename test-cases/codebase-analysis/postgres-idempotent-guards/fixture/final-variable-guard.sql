CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.subscribers (
  id integer PRIMARY KEY,
  email text,
  CONSTRAINT subscriber_email_check CHECK (email <> '')
);

SET plpgsql.variable_conflict = 'use_variable';

DO $$
DECLARE
  conname text := 'subscriber_email_unique';
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'subscriber_email_unique' AND conrelid = 'public.subscribers'::regclass)
  THEN
    ALTER TABLE public.subscribers ADD CONSTRAINT subscriber_email_unique UNIQUE (email);
  END IF;
END $$;
