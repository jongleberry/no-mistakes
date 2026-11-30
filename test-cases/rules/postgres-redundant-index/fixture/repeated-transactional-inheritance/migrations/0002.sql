ALTER TABLE public.parent_entries DROP COLUMN id;
ALTER TABLE public.qualified_child ADD COLUMN local_id integer;
CREATE INDEX qualified_child_idx ON public.qualified_child (local_id);
CREATE INDEX opaque_child_idx ON public.opaque_child (id);
CREATE INDEX detached_child_idx ON public.detached_child (id);
