CREATE SCHEMA archive;
CREATE TABLE archive.labels (
    code pg_catalog.bpchar,
    codes pg_catalog.bpchar[],
    flags pg_catalog.bit,
    masks pg_catalog.bit[],
    physical_codes pg_catalog._bpchar,
    physical_masks pg_catalog._bit,
    letter pg_catalog."char",
    bits pg_catalog.varbit,
    title pg_catalog.varchar,
    small_id pg_catalog.int2,
    id pg_catalog.int4,
    big_id pg_catalog.int8,
    active pg_catalog.bool,
    weight pg_catalog.float4,
    cost pg_catalog.float8,
    local_time pg_catalog.time,
    zoned_time pg_catalog.timetz,
    created pg_catalog.timestamp,
    updated pg_catalog.timestamptz,
    duration pg_catalog.interval
);
CREATE VIEW public.label_types AS
SELECT code, codes, flags, masks, physical_codes, physical_masks, letter, bits,
       title, small_id, id, big_id, active, weight, cost, local_time, zoned_time,
       created, updated, duration FROM archive.labels;
CREATE MATERIALIZED VIEW public.label_snapshot AS
SELECT code, codes, flags, masks FROM archive.labels;
