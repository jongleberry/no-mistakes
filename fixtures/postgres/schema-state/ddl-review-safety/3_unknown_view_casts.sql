CREATE SCHEMA review_alt;
CREATE TYPE public.review_status AS ENUM ('old', 'new');
CREATE TYPE review_alt.review_status AS ENUM ('new');

SELECT pg_catalog.set_config('search_path', 'review_' || 'alt', false);
CREATE VIEW public.review_unqualified_cast AS SELECT 'new'::review_status AS status;
CREATE VIEW public.review_unqualified_literal AS SELECT review_status 'new' AS status;
CREATE VIEW public.review_qualified_cast AS SELECT 'new'::review_alt.review_status AS status;
CREATE VIEW public.review_qualified_literal AS SELECT review_alt.review_status 'new' AS status;
