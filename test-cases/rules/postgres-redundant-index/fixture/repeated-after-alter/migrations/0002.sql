ALTER TABLE public.items ADD COLUMN note text;
ALTER TABLE public.items ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.items DROP COLUMN old_value;
ALTER TABLE public.items RENAME TO current_items;
ALTER TABLE public.parent_items RENAME COLUMN removed TO old_removed;
ALTER TABLE public.parent_items DROP COLUMN old_removed;
ALTER TABLE public.constraint_items ADD CONSTRAINT original_key UNIQUE USING INDEX items_promoted_idx;
ALTER TABLE public.constraint_items RENAME CONSTRAINT original_key TO current_key;
ALTER TABLE public.constraint_items DROP CONSTRAINT current_key;
