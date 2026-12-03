CREATE TABLE public.review_partitioned (id integer) PARTITION BY RANGE (id);
SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
ALTER TABLE review_partitioned RENAME COLUMN id TO renamed_id;
