CREATE TABLE public.review_old_a (id integer);
CREATE TABLE public.review_old_b (id integer);
CREATE TABLE public.review_new_a (id integer);
CREATE TABLE public.review_new_b (id integer);
CREATE VIEW public.review_replaced_a AS SELECT id FROM public.review_old_a;
CREATE VIEW public.review_replaced_b AS SELECT id FROM public.review_old_b;
CREATE VIEW public.review_consumer_a AS SELECT id FROM public.review_replaced_a;
CREATE VIEW public.review_consumer_b AS SELECT id FROM public.review_replaced_b;
CREATE VIEW public.review_survives AS SELECT 1 AS id;

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
CREATE OR REPLACE VIEW public.review_replaced_a AS SELECT id FROM review_new_a;
CREATE OR REPLACE VIEW public.review_replaced_b AS SELECT id FROM review_new_b;
SET search_path TO public;
DROP TABLE public.review_new_a CASCADE;
DROP TABLE public.review_old_b CASCADE;
