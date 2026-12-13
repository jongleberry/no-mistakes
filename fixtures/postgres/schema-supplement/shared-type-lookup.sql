SET search_path TO audit, public;
CREATE TABLE public.entries (
    anchor_id "region.key",
    nearby_ids "region.key"[],
    parent_id "region.key",
    label_id label_key,
    archived_label_id label_key,
    version integer
);
