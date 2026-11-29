ALTER MATERIALIZED VIEW public.review_mv SET SCHEMA archive;
CREATE MATERIALIZED VIEW public.review_mv AS SELECT 1 AS id;
CREATE INDEX review_mv_idx ON public.review_mv (id);
ALTER VIEW public.review_view SET SCHEMA archive;
CREATE VIEW public.review_view AS SELECT 1 AS id;
CREATE TABLE review_parent (id integer) PARTITION BY RANGE (id);
CREATE TABLE review_child PARTITION OF review_parent FOR VALUES FROM (0) TO (10);
CREATE INDEX review_child_idx ON review_child (id);
