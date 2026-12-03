CREATE TABLE public.regclass_target_before_rename (id integer);
CREATE VIEW public.regclass_target_follower AS
SELECT 'public.regclass_target_before_rename'::regclass AS relation_id;
ALTER TABLE public.regclass_target_before_rename RENAME TO regclass_target_after_rename;
DROP TABLE public.regclass_target_after_rename CASCADE;

CREATE TABLE public.trigger_parent_before_rename (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.trigger_rename_child PARTITION OF public.trigger_parent_before_rename DEFAULT;
CREATE FUNCTION public.trigger_rename_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER propagate_rename BEFORE INSERT ON public.trigger_parent_before_rename
FOR EACH ROW EXECUTE FUNCTION public.trigger_rename_fn();
ALTER TABLE public.trigger_parent_before_rename RENAME TO trigger_parent_after_rename;

CREATE TABLE public.constraint_trigger_base (id integer);
CREATE VIEW public.constraint_trigger_reference AS SELECT id FROM public.constraint_trigger_base;
CREATE CONSTRAINT TRIGGER observe_view AFTER INSERT ON public.constraint_trigger_base
FROM public.constraint_trigger_reference DEFERRABLE
FOR EACH ROW EXECUTE FUNCTION public.trigger_rename_fn();
