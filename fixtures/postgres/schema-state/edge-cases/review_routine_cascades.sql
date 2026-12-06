CREATE FUNCTION public.review_bucket(id integer) RETURNS integer IMMUTABLE LANGUAGE SQL AS $$ SELECT id $$;
CREATE FUNCTION public.review_helper() RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.review_caller() RETURNS integer LANGUAGE SQL RETURN public.review_helper();
CREATE FUNCTION public.review_nested() RETURNS integer LANGUAGE SQL BEGIN ATOMIC SELECT public.review_caller(); END;
CREATE FUNCTION public.review_text_body() RETURNS integer LANGUAGE SQL AS $$ SELECT public.review_helper() $$;
CREATE TABLE routine_partitioned (id integer) PARTITION BY RANGE ((public.review_bucket(id)));
CREATE TABLE routine_partition PARTITION OF routine_partitioned DEFAULT;
CREATE TABLE routine_ordinary (id integer);
DROP FUNCTION public.review_bucket(integer) CASCADE;
DROP FUNCTION public.review_helper() CASCADE;

CREATE FUNCTION public.review_choose(integer) RETURNS boolean IMMUTABLE LANGUAGE SQL AS $$ SELECT $1 > 0 $$;
CREATE TABLE external_overload (id integer CHECK (public.review_choose(id::text)));
DROP FUNCTION public.review_choose(integer) CASCADE;
