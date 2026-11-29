DROP DOMAIN review_domain CASCADE;
CREATE DOMAIN review_domain AS integer;
CREATE FUNCTION domain_drop(review_domain) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
DO $$ BEGIN PERFORM 1; END $$;
CREATE FUNCTION alter_after_do() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
ALTER FUNCTION alter_after_do() RENAME TO prior_alter_after_do;
