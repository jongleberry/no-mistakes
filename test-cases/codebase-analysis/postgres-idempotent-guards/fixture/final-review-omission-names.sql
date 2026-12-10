CREATE SCHEMA staging;
CREATE TABLE staging.shared_table (id integer);
CREATE TABLE public.shared_table (id integer);
CREATE VIEW staging.shared_view AS SELECT 1 AS id;
CREATE VIEW public.shared_view AS SELECT 1 AS id;
CREATE TABLE public.ambiguous_kind (id integer);
CREATE TABLE public.only_table (id integer);
CREATE VIEW public.only_view AS SELECT 1 AS id;
