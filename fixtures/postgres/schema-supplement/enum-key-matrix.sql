CREATE TYPE public.text AS ENUM ('draft', 'live');
CREATE TYPE public.row_state AS ENUM ('new', 'done');
CREATE TYPE public.retired_state AS ENUM ('old');
CREATE TYPE public."bool" AS ENUM ('yes', 'no');
CREATE TABLE public.rooms (
  title pg_catalog.text NOT NULL,
  status public.text NOT NULL,
  state public.row_state NOT NULL,
  states public.row_state[] NOT NULL
);
CREATE SCHEMA audit;
CREATE TABLE audit.control (id integer);
