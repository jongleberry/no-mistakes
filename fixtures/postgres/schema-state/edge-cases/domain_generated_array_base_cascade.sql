CREATE SCHEMA audit;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN audit.quantity AS integer;
CREATE DOMAIN public.quantity_list AS public._quantity;
CREATE DOMAIN public.checked_list AS public.quantity_list;
CREATE DOMAIN public.list_groups AS _quantity_list;
CREATE DOMAIN public.exact_list AS public.quantity[];
CREATE DOMAIN audit.quantity_list AS audit._quantity;
CREATE TABLE public.orders (id integer, amounts public.quantity_list);
CREATE TABLE public.checked_orders (id integer, amounts public.checked_list);
CREATE TABLE public.grouped_orders (id integer, amounts public.list_groups);
CREATE TABLE public.exact_orders (id integer, amounts public.exact_list);
CREATE TABLE audit.orders (id integer, amounts audit.quantity_list);
CREATE TABLE public.generated_orders (
    id integer,
    amounts integer GENERATED ALWAYS AS (cardinality(NULL::public.checked_list)) STORED
);
CREATE FUNCTION public.read_list(public.checked_list) RETURNS integer
    LANGUAGE sql AS 'SELECT 1';
CREATE VIEW public.list_report AS SELECT NULL::public.checked_list AS amounts;
DROP DOMAIN public.quantity CASCADE;
