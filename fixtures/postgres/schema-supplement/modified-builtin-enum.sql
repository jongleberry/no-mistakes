CREATE TYPE public."numeric(10,2)" AS ENUM ('exact', 'rounded');
CREATE TABLE public.measurements (
  amount numeric(10,2) NOT NULL,
  state public."numeric(10,2)" NOT NULL
);
CREATE SCHEMA audit;
CREATE TABLE audit.control (id integer);
