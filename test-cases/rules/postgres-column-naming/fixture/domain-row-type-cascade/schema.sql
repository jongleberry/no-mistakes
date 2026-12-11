CREATE SCHEMA source_data;
CREATE TABLE source_data.shapes (id integer);
CREATE TABLE source_data.other_shapes (id integer);
CREATE DOMAIN public.shape_value AS source_data.shapes;
CREATE DOMAIN public.other_shape_value AS source_data.other_shapes;
CREATE TABLE public.samples (
    "removedValue" public.shape_value,
    "remainingValue" public.other_shape_value
);
DROP TABLE source_data.shapes CASCADE;
