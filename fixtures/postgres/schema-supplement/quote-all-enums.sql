CREATE TYPE public.row_state AS ENUM ('new', 'done');
CREATE TYPE public."bigint" AS ENUM ('one', 'two');
CREATE TABLE public."QuoteAllProbe" (
    id bigint NOT NULL,
    state public.row_state NOT NULL,
    states public.row_state[] NOT NULL,
    enum_bigint public."bigint" NOT NULL
);
CREATE SCHEMA audit;
CREATE TABLE audit."ControlTable" (id integer);
