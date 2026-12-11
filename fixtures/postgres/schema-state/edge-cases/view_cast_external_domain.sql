CREATE SCHEMA app;
CREATE SCHEMA fallback;
CREATE TYPE fallback.state_code AS ENUM ('open');
CREATE DOMAIN app.state_code AS external.base_type;
SET search_path TO app, fallback;
CREATE VIEW public.uses_domain AS SELECT NULL::state_code AS state;
CREATE VIEW public.uses_enum AS SELECT NULL::fallback.state_code AS state;
DROP TYPE app.state_code CASCADE;
