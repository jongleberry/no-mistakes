CREATE DOMAIN user_id AS uuid;
CREATE DOMAIN citext AS text;
CREATE SCHEMA shared;
CREATE DOMAIN shared.email AS text;

CREATE TYPE public.priority AS ENUM ('low', 'high');
CREATE TYPE shared."BadPriority" AS ENUM ('bad');

CREATE TABLE orders (
  id uuid,
  customer_id uuid,
  copy_id uuid GENERATED ALWAYS AS (id) STORED,
  shadow_id uuid GENERATED ALWAYS AS (customer_id) STORED,
  note jsonb,
  meta json,
  label citext,
  email shared.email,
  priority priority,
  quoted shared."BadPriority",
  created_at timestamp(3) with time zone,
  names user_id[],
  tags jsonb[],
  amount numeric(10, 2),
  PRIMARY KEY (id)
);

CREATE TABLE customers (
  id uuid,
  login user_id,
  PRIMARY KEY (id)
);

CREATE TABLE users (
  id uuid,
  PRIMARY KEY (id)
);

CREATE TABLE sessions (
  id uuid,
  token uuid,
  cursor uuid,
  PRIMARY KEY (id)
);

CREATE TABLE nodes (
  id uuid,
  root_id uuid GENERATED ALWAYS AS (id) STORED,
  parent_id uuid,
  PRIMARY KEY (id)
);

ALTER TABLE orders ADD CONSTRAINT orders_customer_id_fkey FOREIGN KEY (customer_id) REFERENCES customers (id);
ALTER TABLE customers ADD CONSTRAINT customers_login_fkey FOREIGN KEY (login) REFERENCES users (id);

ALTER TABLE nodes ADD CONSTRAINT nodes_parent_id_check CHECK ((parent_id = id));
