CREATE FUNCTION signature_catalog(smallint, bigint, bool, float(25), decimal(8,2),
    character varying(15), timestamp(3), time(3) with time zone, time(3),
    varbit(6), interval day to second, bytea, date, json, jsonb, regclass,
    uuid ARRAY[2]) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION signature_catalog(pg_catalog.int2, pg_catalog.int8, pg_catalog.bool,
    pg_catalog.float8, pg_catalog.numeric, pg_catalog.varchar, pg_catalog.timestamp,
    pg_catalog.timetz, pg_catalog.time, pg_catalog.varbit, pg_catalog.interval,
    pg_catalog.bytea, pg_catalog.date, pg_catalog.json, pg_catalog.jsonb,
    pg_catalog.regclass, pg_catalog._uuid) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
