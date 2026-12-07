CREATE TABLE public.type_idx_t(id int);
CREATE INDEX type_idx_t_id_idx ON public.type_idx_t((id::text));
ALTER TYPE my_enum RENAME TO my_enum_v2;
