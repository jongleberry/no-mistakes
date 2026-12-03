CREATE SCHEMA alias_lookup;
CREATE TYPE alias_lookup.int2 AS ENUM ('custom');
CREATE TYPE alias_lookup.int4 AS ENUM ('custom');
CREATE TYPE alias_lookup.float4 AS ENUM ('custom');
CREATE TYPE alias_lookup.float8 AS ENUM ('custom');
CREATE TYPE alias_lookup.timetz AS ENUM ('custom');

SET search_path = alias_lookup, pg_catalog;
CREATE TABLE public.physical_aliases (
    short_value int2,
    integer_value int4,
    real_values float4[],
    float_value float8,
    time_value timetz,
    sql_integer integer,
    sql_real real,
    sql_float double precision,
    sql_time time with time zone
);
