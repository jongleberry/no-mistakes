CREATE SCHEMA archive;
CREATE TABLE archive.records (id integer);
CREATE TABLE public.records (id integer PRIMARY KEY);
INSERT INTO archive.records (id) VALUES (1), (1);
SET search_path TO archive, public;
CREATE VIEW public.record_view AS SELECT id FROM records;
CREATE VIEW public.cte_view AS
  WITH local_records AS (SELECT id FROM records)
  SELECT id FROM local_records;
CREATE VIEW public.shadowed_view AS
  SELECT archive_row.id FROM records AS archive_row
  WHERE EXISTS (WITH records AS (SELECT 1 AS id) SELECT id FROM records);
CREATE VIEW public.unqualified_table_view AS TABLE records;
CREATE VIEW public.qualified_table_view AS TABLE archive.records;
RESET search_path;
