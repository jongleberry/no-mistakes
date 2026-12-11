CREATE TABLE public.hash_probe (
  id integer NOT NULL
);
CREATE INDEX hash_probe_id_idx ON public.hash_probe USING hash (id);
