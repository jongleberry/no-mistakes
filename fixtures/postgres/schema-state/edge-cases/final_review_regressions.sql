CREATE SCHEMA app;
SET search_path = pg_temp, app, public;
CREATE TABLE non_temp_in_app (id integer PRIMARY KEY);
SET search_path = pg_temp;
CREATE TABLE non_temp_fallback (id integer PRIMARY KEY);
