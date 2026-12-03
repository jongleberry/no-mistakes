CREATE SCHEMA billing;
SET search_path = billing, public;

CREATE TABLE invoices (
  id bigserial PRIMARY KEY,
  amount integer NOT NULL CHECK (amount >= 0),
  code text UNIQUE
);

CREATE TEMP TABLE scratch_work (
  id integer PRIMARY KEY
);

CREATE INDEX invoices_amount_idx ON invoices (amount);
DROP INDEX invoices_amount_idx;

BEGIN;
CREATE TABLE rolled_back_table (id integer PRIMARY KEY);
ROLLBACK;

CREATE TABLE temp_drop_me (id integer PRIMARY KEY);
DROP TABLE temp_drop_me;
DROP TABLE IF EXISTS never_existed CASCADE;
DROP INDEX IF EXISTS never_existed_idx CASCADE;
DROP SEQUENCE IF EXISTS never_existed_seq CASCADE;

RESET search_path;
CREATE TABLE public_after_reset (id integer PRIMARY KEY);
