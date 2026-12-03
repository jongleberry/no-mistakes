CREATE TABLE public.view_tail_order_external (id integer);
CREATE VIEW public.view_tail_externally_commented AS SELECT id FROM public.view_tail_order_external;
CREATE SCHEMA view_tail_external;
CREATE TYPE view_tail_external._independent_enum AS ENUM ('initial');
CREATE TYPE view_tail_external.outside_unused AS ENUM ('initial');
CREATE TYPE view_tail_external.outside_renamed AS ENUM ('initial');
