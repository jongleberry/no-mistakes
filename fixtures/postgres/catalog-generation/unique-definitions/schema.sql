-- Ordinary and deferred unique constraints on otherwise identical tables.
CREATE SCHEMA unique_defs_ordinary;
CREATE TABLE unique_defs_ordinary.accounts (
  id bigint PRIMARY KEY,
  email text NOT NULL,
  CONSTRAINT accounts_email_key UNIQUE (email)
);

CREATE SCHEMA unique_defs_deferred;
CREATE TABLE unique_defs_deferred.accounts (
  id bigint PRIMARY KEY,
  email text NOT NULL,
  CONSTRAINT accounts_email_key UNIQUE (email) DEFERRABLE INITIALLY DEFERRED
);
