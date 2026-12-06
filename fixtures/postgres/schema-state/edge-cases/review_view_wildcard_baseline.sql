CREATE TABLE public.projection_external (value integer);
CREATE VIEW public.untracked_rename_view AS SELECT value FROM public.projection_external;
