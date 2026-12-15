CREATE SCHEMA app;
CREATE TYPE app.payload AS (code integer);
CREATE TABLE app.items (details app._payload);
CREATE TABLE app.control (details integer);
DROP ROUTINE IF EXISTS app.retired();
DROP TYPE IF EXISTS app.payload CASCADE;
