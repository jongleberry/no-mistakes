CREATE SCHEMA auxiliary_external;
CREATE TYPE auxiliary_external.status AS ENUM ('active');
CREATE VIEW auxiliary_external.status_items AS SELECT 'active'::auxiliary_external.status AS item;
CREATE FUNCTION auxiliary_external.audit() RETURNS integer LANGUAGE sql AS $$ SELECT 0 $$;
CREATE FUNCTION auxiliary_external.disposable() RETURNS integer LANGUAGE sql AS $$ SELECT 0 $$;
CREATE VIEW auxiliary_external.disposable AS SELECT 0 AS item;
CREATE FUNCTION auxiliary_external.derived_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RETURN NEW;
END
$$;
