CREATE SCHEMA audit;
CREATE TYPE public.state AS ENUM ('open');
CREATE DOMAIN audit.state AS text;
CREATE DOMAIN public.order_state AS public.state;
CREATE TABLE public.orders (id uuid, state public.order_state);
CREATE TABLE audit.archives (id uuid, state audit.state);
SET search_path TO audit, public;
DROP TYPE state CASCADE;

CREATE TYPE public.phase AS ENUM ('open');
CREATE DOMAIN public.phase_code AS public.phase;
CREATE TABLE public.jobs (phase public.phase_code) PARTITION BY LIST (phase);
CREATE TABLE public.jobs_open PARTITION OF public.jobs FOR VALUES IN ('open');
DROP TYPE public.phase CASCADE;

CREATE TABLE public.payload (id uuid);
CREATE DOMAIN public.payload_domain AS public.payload;
CREATE TABLE public.logs (body public.payload_domain);
ALTER TABLE public.payload RENAME TO payload_v2;
CREATE TYPE public.payload AS ENUM ('replacement');
DROP TYPE public.payload CASCADE;

CREATE DOMAIN public.positive_amount AS integer CHECK (VALUE > 0);
CREATE DOMAIN public.checked_amount AS public.positive_amount;
CREATE DOMAIN audit.checked_amount AS integer;
SET search_path TO public, audit;
CREATE TABLE public.payments (
  amount integer,
  verified integer GENERATED ALWAYS AS ((amount::public.positive_amount)::integer) STORED,
  checked integer GENERATED ALWAYS AS ((amount::checked_amount)::integer) STORED,
  audit_amount integer GENERATED ALWAYS AS ((amount::audit.checked_amount)::integer) STORED,
  CONSTRAINT verifies_amount CHECK (amount::public.positive_amount IS NOT NULL)
);
SET search_path TO audit, public;
CREATE TABLE audit.payments (
  amount integer,
  checked integer GENERATED ALWAYS AS ((amount::checked_amount)::integer) STORED
);
DROP TYPE public.positive_amount CASCADE;
