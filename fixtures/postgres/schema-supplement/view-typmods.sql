CREATE SCHEMA archive;
CREATE TYPE archive.label AS ENUM ('sample');
CREATE TABLE archive.entries (
    code pg_catalog.bpchar,
    title pg_catalog.varchar(5),
    tags pg_catalog.varchar(8)[],
    codes pg_catalog.bpchar[],
    fixed pg_catalog.bpchar(3),
    price pg_catalog.numeric(9,2),
    category archive.label
);
CREATE VIEW public.entry_summary AS
SELECT code, title, tags, codes, fixed, price, category FROM archive.entries;
