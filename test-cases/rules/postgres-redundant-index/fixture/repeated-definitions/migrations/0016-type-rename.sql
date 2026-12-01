ALTER TYPE review_kind RENAME TO prior_review_kind;
CREATE TYPE review_kind AS ENUM ('new');
CREATE FUNCTION type_rename(review_kind) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
CREATE DOMAIN review_domain AS integer;
CREATE FUNCTION domain_drop(review_domain) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
