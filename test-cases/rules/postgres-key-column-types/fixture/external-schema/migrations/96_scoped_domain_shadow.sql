CREATE SCHEMA audit;
CREATE TYPE public.state_code AS ENUM ('active');
CREATE DOMAIN audit.state_code AS text;
SET search_path TO audit, public;
CREATE TABLE audit.orders (id state_code PRIMARY KEY, states state_code[]);
