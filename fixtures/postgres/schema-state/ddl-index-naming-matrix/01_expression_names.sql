CREATE SCHEMA naming;
CREATE TYPE naming."Coordinate" AS (x bigint, y bigint);
CREATE TABLE naming.root (id int, payload text) PARTITION BY RANGE (id);
CREATE TABLE naming.branch PARTITION OF naming.root DEFAULT;
CREATE INDEX indexed_qualified_column ON naming.root (((root.id)::bigint));
CREATE INDEX indexed_collation ON naming.root ((payload COLLATE "C"));
CREATE INDEX indexed_array_cast ON naming.root (((ARRAY[id] || ARRAY[2])::bigint[]));
CREATE INDEX indexed_catalog_cast ON naming.root (((id + 3)::pg_catalog.int8));
CREATE INDEX indexed_named_cast ON naming.root
    (((((id + 1), (id + 2))::naming."Coordinate")));
CREATE INDEX indexed_unaliased_cast ON naming.root (((id + 1)::numeric));
CREATE INDEX indexed_case_without_else ON naming.root ((CASE WHEN id > 0 THEN id END));
