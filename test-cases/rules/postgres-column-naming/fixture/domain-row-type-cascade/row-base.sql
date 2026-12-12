CREATE TABLE public.shapes (id integer);
CREATE DOMAIN public.shape_value AS shapes;
CREATE TABLE public.samples (value public.shape_value);
