CREATE TABLE public.rename_subject (id integer);
CREATE TABLE public.rename_control (id integer);

ALTER TABLE public.rename_subject RENAME AS unsupported_name;
ALTER TABLE public.rename_control RENAME TO renamed_control;
