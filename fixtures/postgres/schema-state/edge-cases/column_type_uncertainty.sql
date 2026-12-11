CREATE TYPE public.record_state AS ENUM ('open', 'closed');
SET search_path TO archive, public;
CREATE TABLE public.records (
    outside record_state[],
    shadowed external_type,
    known record_state
);
SET search_path TO audit, public;
ALTER TABLE public.records ALTER COLUMN outside TYPE external_type;
ALTER TABLE public.records ALTER COLUMN shadowed TYPE record_state[];
ALTER TABLE public.records ALTER COLUMN known TYPE public.record_state;

CREATE TYPE public.retired_state AS ENUM ('retired');
CREATE DOMAIN audit.retired_state AS text;
DROP DOMAIN audit.retired_state;
CREATE TABLE public.after_drop (state retired_state);
CREATE TYPE audit.retired_state AS RANGE (SUBTYPE = integer);
CREATE TABLE public.after_unmodeled_ddl (state retired_state);
