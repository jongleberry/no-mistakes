CREATE TABLE accounts (
  id uuid PRIMARY KEY,
  email text NOT NULL UNIQUE
);

CREATE UNIQUE INDEX accounts_active_email ON accounts (email) WHERE email <> '';

CREATE TABLE legacy_accounts () INHERITS (accounts);

CREATE TABLE events (
  id uuid PRIMARY KEY
) PARTITION BY RANGE (id);

CREATE TABLE events_2026 PARTITION OF events DEFAULT;

CREATE TABLE profiles (
  id uuid PRIMARY KEY
);
