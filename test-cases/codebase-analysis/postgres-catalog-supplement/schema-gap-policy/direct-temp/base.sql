CREATE SCHEMA tenant;
CREATE TABLE tenant.items (id integer);
CREATE TABLE public.items (id integer);
DO $$
BEGIN
  IF false THEN
    COMMENT ON TABLE public.items IS 'conditional';
  END IF;
END $$;
