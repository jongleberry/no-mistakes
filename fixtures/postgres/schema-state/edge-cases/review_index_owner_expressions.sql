CREATE TABLE public.old_index_owner (id integer);
CREATE INDEX old_owner_idx ON public.old_index_owner ((old_index_owner.id + 1))
    WHERE public.old_index_owner.id > 0;
CREATE TABLE public.copied_index_owner (LIKE public.old_index_owner INCLUDING INDEXES);
ALTER TABLE public.old_index_owner RENAME TO renamed_index_owner;
