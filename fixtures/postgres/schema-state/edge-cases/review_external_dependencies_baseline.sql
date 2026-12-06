CREATE SCHEMA review_external;
CREATE TYPE review_external.mood AS ENUM ('ok');
CREATE FUNCTION review_external.allowed(integer) RETURNS boolean IMMUTABLE LANGUAGE SQL AS $$ SELECT $1 > 0 $$;
CREATE FUNCTION public.review_choose(text) RETURNS boolean IMMUTABLE LANGUAGE SQL AS $$ SELECT $1 IS NOT NULL $$;
