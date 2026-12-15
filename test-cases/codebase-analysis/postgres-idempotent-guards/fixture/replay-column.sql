CREATE TABLE public.items (id integer, legacy_id integer);
CREATE VIEW public.item_view AS SELECT legacy_id FROM public.items;
DO $$ BEGIN
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.item_view RENAME TO moved';
  END IF;
END $$;
ALTER TABLE public.items DROP COLUMN legacy_id CASCADE;
CREATE TABLE IF NOT EXISTS public.moved (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
