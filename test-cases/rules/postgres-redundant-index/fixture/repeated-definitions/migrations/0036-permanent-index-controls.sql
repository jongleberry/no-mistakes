CREATE TABLE persistent_temp_control (id integer);
CREATE INDEX regular_temp_short_idx ON public.persistent_temp_control (id);
CREATE INDEX regular_temp_long_idx ON public.persistent_temp_control (id);
CREATE INDEX qualified_temp_idx ON public.persistent_temp_control (id);
