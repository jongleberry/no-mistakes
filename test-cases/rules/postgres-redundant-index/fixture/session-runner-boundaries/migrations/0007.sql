CREATE TABLE public.resets (id integer);
RESET search_path;
CREATE INDEX resets_idx ON public.resets (id);
