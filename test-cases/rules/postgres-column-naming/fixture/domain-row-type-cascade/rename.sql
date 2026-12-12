CREATE SCHEMA source_data;
CREATE TABLE source_data.shapes (id integer);
CREATE DOMAIN public.shape_value AS source_data.shapes;
CREATE DOMAIN public.shape_value_list AS public.shape_value[];
ALTER TABLE source_data.shapes RENAME TO archived_shapes;
CREATE TABLE source_data.shapes (id integer);
CREATE DOMAIN public.new_shape_value AS source_data.shapes;
CREATE TABLE public.samples (
    "removedValue" public.shape_value_list,
    "remainingValue" public.new_shape_value
);
DROP TABLE source_data.archived_shapes CASCADE;
