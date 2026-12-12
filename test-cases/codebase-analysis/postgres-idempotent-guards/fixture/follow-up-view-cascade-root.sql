CREATE VIEW public.parent_view AS SELECT 1 AS id;
CREATE VIEW public.child_view AS SELECT id FROM public.parent_view;
CREATE VIEW public.confirmed_parent AS SELECT 1 AS id;
CREATE VIEW public.confirmed_child AS SELECT id FROM public.confirmed_parent;
CREATE TABLE public.parent_table (id integer PRIMARY KEY);
CREATE VIEW public.table_child AS SELECT id FROM public.parent_table;
DO $$ BEGIN
  IF current_setting('migration.move_roots', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.child_view RENAME TO moved_child';
    EXECUTE 'ALTER VIEW public.parent_view RENAME TO archived_parent';
    EXECUTE 'ALTER VIEW public.confirmed_child RENAME TO confirmed_moved';
    EXECUTE 'ALTER VIEW public.table_child RENAME TO table_moved';
    EXECUTE 'ALTER TABLE public.parent_table RENAME TO archived_table';
  END IF;
END $$;
DROP VIEW IF EXISTS public.parent_view CASCADE;
DROP VIEW public.confirmed_parent CASCADE;
DROP TABLE IF EXISTS public.parent_table CASCADE;
CREATE TABLE IF NOT EXISTS public.moved_child (id integer PRIMARY KEY);
CREATE TABLE IF NOT EXISTS public.confirmed_moved (id integer);
CREATE TABLE IF NOT EXISTS public.table_moved (id integer PRIMARY KEY);
