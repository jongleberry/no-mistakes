CREATE SCHEMA app;
SET search_path = pg_catalog, app;
CREATE TABLE app.orders (phase varchar, CONSTRAINT paid CHECK (phase IN ('paid')));
CREATE INDEX paid_idx ON app.orders (phase) WHERE phase = 'paid';
