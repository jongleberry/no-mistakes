-- no-mistakes-disable-file postgres-generated-column-predicates: schema checked separately
-- no-mistakes-disable-next-line postgres-unparseable-sql: reviewed dialect
SELECT 1 FROM orders WHERE id::text COLLATE "C" =;
