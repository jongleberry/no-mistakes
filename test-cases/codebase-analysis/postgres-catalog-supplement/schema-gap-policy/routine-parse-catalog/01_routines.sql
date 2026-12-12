CREATE SCHEMA app;
CREATE TABLE app.accounts (id bigint NOT NULL);
CREATE FUNCTION app.calc() RETURNS integer LANGUAGE plpgsql AS $$
BEGIN
    RETURN 1;
END
