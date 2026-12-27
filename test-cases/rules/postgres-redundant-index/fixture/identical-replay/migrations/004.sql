SELECT pg_catalog.set_config('search_path', '', false);
CREATE TABLE public.dumped (id bigint PRIMARY KEY, ref int);
CREATE INDEX dumped_id ON public.dumped (id);
CREATE INDEX dumped_a ON public.dumped (ref);
CREATE INDEX dumped_b ON public.dumped (ref);
