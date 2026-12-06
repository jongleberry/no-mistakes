CREATE SCHEMA scoped_type;
CREATE TYPE scoped_type."RouteState" AS ENUM ('open', 'closed');
CREATE TABLE scoped_type.independent (state text);
CREATE TABLE scoped_type.root (id int, state text) PARTITION BY RANGE (id);
CREATE TABLE scoped_type.child PARTITION OF scoped_type.root DEFAULT;
ALTER TABLE ONLY scoped_type.independent ALTER COLUMN state
    SET DATA TYPE scoped_type."RouteState" USING state::scoped_type."RouteState";
ALTER TABLE scoped_type.root ALTER COLUMN state
    TYPE scoped_type."RouteState" USING state::scoped_type."RouteState";
