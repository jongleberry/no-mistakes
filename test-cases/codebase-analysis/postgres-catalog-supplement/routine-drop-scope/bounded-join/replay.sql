CREATE SCHEMA app;
CREATE TABLE app.accounts (account_id integer PRIMARY KEY);
CREATE TABLE app.profiles (profile_id integer PRIMARY KEY);
DROP ROUTINE IF EXISTS legacy.retired() RESTRICT;
