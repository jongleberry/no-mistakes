CREATE TABLE public.part_ren(id int) PARTITION BY RANGE (id);
ALTER TABLE public.part_ren RENAME COLUMN id TO key_id;

CREATE TABLE public.nnd_t(
  a int UNIQUE NULLS NOT DISTINCT,
  b int,
  UNIQUE NULLS NOT DISTINCT (b)
);

CREATE TABLE public.def_parent(id int PRIMARY KEY);
CREATE VIEW public.def_t_seq_col_seq AS SELECT 1;
CREATE TABLE public.def_t(
  u int UNIQUE INITIALLY DEFERRED,
  pid int REFERENCES public.def_parent(id) INITIALLY DEFERRED
);
ALTER TABLE public.def_t ADD COLUMN seq_col serial;

CREATE VIEW public.vt_pkey AS SELECT 1;
CREATE VIEW public.vt_id_seq AS SELECT 1;
CREATE TABLE public.vt(id serial PRIMARY KEY);

SELECT set_config('search_path', 'public' || '', false);
CREATE TEMP SEQUENCE s;
RESET search_path;
CREATE SEQUENCE public.s;
DROP SEQUENCE s;
CREATE TABLE IF NOT EXISTS public.s(id int);

SELECT set_config('search_path', 'public' || '', false);
CREATE TEMP SEQUENCE s_tmp;
DROP SEQUENCE s_tmp;
RESET search_path;
CREATE TABLE public.s_tmp(id int);
CREATE TEMP TABLE IF NOT EXISTS s_tmp(id int);
DROP TABLE s_tmp;

CREATE TABLE public.inh_parent(id int);
CREATE TABLE public.inh_child(label text) INHERITS (public.inh_parent);
ALTER TABLE public.inh_child RENAME COLUMN label TO description;
DROP TABLE public.inh_parent CASCADE;
