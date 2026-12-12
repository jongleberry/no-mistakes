CREATE SCHEMA app;
CREATE TABLE app.accounts (id bigint NOT NULL);
DROP ROUTINE IF EXISTS app.retired() RESTRICT;
