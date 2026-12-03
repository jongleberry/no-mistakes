CREATE SCHEMA app_diff;
SET search_path = app_diff, pg_catalog;

CREATE TABLE accounts (
  id serial PRIMARY KEY,
  tenant_id integer NOT NULL,
  email text NOT NULL,
  display_name varchar(120) DEFAULT ''::character varying,
  active boolean NOT NULL DEFAULT true,
  balance numeric(12,2) NOT NULL DEFAULT 0,
  created_at timestamptz NOT NULL DEFAULT now(),
  full_label text GENERATED ALWAYS AS ((email || ' '::text) || COALESCE(display_name, ''::character varying)::text) STORED,
  CONSTRAINT accounts_email_key UNIQUE (email),
  CONSTRAINT accounts_balance_check CHECK (balance >= 0::numeric)
);

COMMENT ON TABLE accounts IS 'Application accounts';
COMMENT ON COLUMN accounts.email IS 'Unique login address';
