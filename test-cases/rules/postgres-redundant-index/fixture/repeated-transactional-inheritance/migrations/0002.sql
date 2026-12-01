ALTER TABLE public.parent_entries DROP COLUMN id;
ALTER TABLE public.qualified_current ADD COLUMN local_id integer;
CREATE INDEX qualified_child_idx ON public.qualified_current (local_id);
CREATE INDEX opaque_child_idx ON public.opaque_child (id);
CREATE INDEX detached_child_idx ON public.detached_child (id);
ALTER TABLE public.qualified_current ADD COLUMN unindexed integer;
ALTER TABLE public.qualified_current RENAME COLUMN unindexed TO renamed;
CREATE INDEX diamond_leaf_idx ON public.diamond_leaf (shared_id);
