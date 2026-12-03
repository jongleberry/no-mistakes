CREATE SCHEMA reference_fixture;
CREATE TABLE reference_fixture.removed_relation (id integer);
CREATE TABLE reference_fixture.other_relation (id integer);

CREATE TABLE public.qualified_implicit (value pg_catalog.regclass DEFAULT 'reference_fixture.removed_relation');
CREATE TABLE public.null_implicit (value pg_catalog.regclass DEFAULT NULL);
CREATE TABLE public.numeric_oid (value pg_catalog.regclass DEFAULT '0');
CREATE TABLE public.nested_regclass (
    value bigint DEFAULT pg_catalog.pg_relation_size(
        ('reference_fixture.removed_relation'::text)::regclass
    )
);
CREATE TABLE public.runtime_regclass (
    value bigint DEFAULT pg_catalog.pg_relation_size(
        pg_catalog.to_regclass('reference_fixture.removed_relation')
    )
);
CREATE TABLE public.nested_regclass_control (
    value bigint DEFAULT pg_catalog.pg_relation_size('reference_fixture.other_relation'::regclass)
);
CREATE FUNCTION public.nextval(value integer) RETURNS integer LANGUAGE sql RETURN value;
CREATE TABLE public.named_arg_control (value integer DEFAULT public.nextval(value => 1));
DROP TABLE reference_fixture.removed_relation CASCADE;
