CREATE SCHEMA builtin_dependency;
CREATE SCHEMA unrelated_schema;
CREATE TABLE builtin_dependency.measured (id integer);
CREATE TABLE unrelated_schema.measured (id integer);
CREATE FUNCTION unrelated_schema.pg_relation_size(label text) RETURNS bigint LANGUAGE sql RETURN 3;
CREATE TABLE builtin_dependency.has_defaults (
    physical_bytes bigint DEFAULT pg_catalog.pg_relation_size('builtin_dependency.measured'),
    total_bytes bigint DEFAULT pg_catalog.pg_total_relation_size('builtin_dependency.measured')
);
CREATE TABLE builtin_dependency.custom_default (
    physical_bytes bigint DEFAULT unrelated_schema.pg_relation_size('builtin_dependency.measured')
);
CREATE TABLE builtin_dependency.other_default (
    physical_bytes bigint DEFAULT pg_catalog.pg_relation_size('unrelated_schema.measured')
);
DROP TABLE builtin_dependency.measured CASCADE;
