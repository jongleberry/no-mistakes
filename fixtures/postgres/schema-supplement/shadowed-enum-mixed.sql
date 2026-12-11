CREATE TYPE public.text AS ENUM ('draft', 'live');
CREATE TABLE public.rooms (
  title pg_catalog.text NOT NULL,
  status public.text NOT NULL
);
CREATE SCHEMA audit;
CREATE TABLE audit.control (id integer);
