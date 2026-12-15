CREATE SCHEMA app;
CREATE SCHEMA fallback;
CREATE TYPE app.state_code AS ENUM ('open');
CREATE DOMAIN fallback._state_code AS external.base;
SET search_path TO app, fallback;
CREATE MATERIALIZED VIEW public.report AS SELECT NULL::_state_code AS states;
DROP TYPE fallback._state_code CASCADE;
