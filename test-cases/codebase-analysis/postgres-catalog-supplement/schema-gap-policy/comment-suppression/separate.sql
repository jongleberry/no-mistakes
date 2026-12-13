CREATE TABLE public.items (id integer, label text);
SET search_path TO "$user", public;
-- no-mistakes-disable-next-line postgres-required-comments: pending identifier documentation
COMMENT ON COLUMN items.id IS 'identifier';
COMMENT ON COLUMN items.label IS 'description';
