CREATE TYPE mood AS ENUM ('ok', 'sad');
CREATE SCHEMA billing;
CREATE SEQUENCE invoice_number;
CREATE TABLE invoices (
  id bigint PRIMARY KEY,
  number bigint NOT NULL DEFAULT nextval('invoice_number'),
  paid_at timestamptz,
  due timestamptz
);
