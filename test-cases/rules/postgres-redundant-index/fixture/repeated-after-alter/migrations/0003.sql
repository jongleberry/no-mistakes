CREATE INDEX items_old_idx ON public.current_items (note);
CREATE INDEX items_keep_idx ON public.current_items (keep_value);
CREATE INDEX items_id_idx ON public.current_items (id);
CREATE FUNCTION public.item_count() RETURNS bigint LANGUAGE SQL AS 'SELECT COUNT(*) FROM public.current_items';
CREATE INDEX child_removed_idx ON public.child_items (stable);
CREATE INDEX unrelated_removed_idx ON public.unrelated_items (removed);
CREATE UNIQUE INDEX items_promoted_idx ON public.constraint_items (another_key);
CREATE TABLE public.items (keep_value text);
CREATE FUNCTION public.inspect_item(value public.items[]) RETURNS integer LANGUAGE SQL AS 'SELECT cardinality(value)';
