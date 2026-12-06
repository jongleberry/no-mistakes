CREATE TABLE wildcard_source (zeta integer, alpha text, "Mixed Case" integer);
CREATE VIEW wildcard_original AS SELECT * FROM wildcard_source;
CREATE VIEW wildcard_table AS TABLE public.wildcard_source;
CREATE VIEW wildcard_aliased ("External Zeta", "External Alpha") AS
    SELECT src.* FROM wildcard_source AS src;
CREATE MATERIALIZED VIEW wildcard_materialized AS
    SELECT public.wildcard_source.* FROM public.wildcard_source WITH NO DATA;
CREATE VIEW wildcard_count AS SELECT pg_catalog.count(*) AS rows FROM wildcard_source;
CREATE VIEW wildcard_joined AS SELECT left_source.*
    FROM wildcard_source AS left_source CROSS JOIN wildcard_source AS right_source;
CREATE VIEW wildcard_positional_aliases AS
    SELECT src.* FROM wildcard_source AS src(later);
ALTER TABLE wildcard_source ADD COLUMN later boolean;
