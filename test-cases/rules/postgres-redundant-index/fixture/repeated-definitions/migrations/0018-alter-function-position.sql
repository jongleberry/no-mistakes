CREATE FUNCTION alter_after_do() RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
CREATE TYPE tenant.status AS ENUM ('active');
SET search_path = tenant, public;
