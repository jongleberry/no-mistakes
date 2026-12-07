CREATE TABLE public.rename_observer (id integer PRIMARY KEY);
ALTER VIEW public.untracked_rename_view RENAME TO renamed_untracked_view;
