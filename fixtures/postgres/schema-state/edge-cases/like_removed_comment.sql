CREATE TABLE public.base_items (id external_id);
CREATE TABLE public.template_items (id external_id);
COMMENT ON COLUMN public.template_items.id IS 'Old description';
COMMENT ON COLUMN public.template_items.id IS NULL;
CREATE TABLE public.child_items (
    LIKE public.template_items INCLUDING COMMENTS
) INHERITS (public.base_items);
