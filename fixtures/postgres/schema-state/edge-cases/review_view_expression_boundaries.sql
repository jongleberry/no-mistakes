CREATE TABLE public.coverage_managed_source (value integer, removable integer);
CREATE VIEW public.known_and_untracked_sources AS
SELECT managed.value AS managed, untracked.value AS untracked
FROM coverage_managed_source AS managed, coverage_untracked_source AS untracked;
CREATE VIEW public.wildcard_untracked_source AS SELECT * FROM coverage_untracked_source;
CREATE VIEW public.values_queries AS VALUES (1), (2);

CREATE VIEW public.distinct_input AS
SELECT DISTINCT ON (value) value FROM public.coverage_managed_source;
CREATE VIEW public.distinct_duplicate_name (first_value, second_value) AS
SELECT DISTINCT ON (value) value, value FROM public.coverage_managed_source;
ALTER TABLE public.coverage_managed_source DROP COLUMN removable CASCADE;
