CREATE DOMAIN order_id_domain AS uuid;

CREATE TYPE order_flag_kinds AS ENUM ('active', 'paused');

CREATE TABLE currencies (
  id uuid,
  code text,
  CONSTRAINT currencies_pkey PRIMARY KEY (id),
  CONSTRAINT currencies_code_key UNIQUE (code)
);

CREATE TABLE orders (
  id uuid,
  code text,
  locale character varying(32),
  currency_code text,
  parent_id uuid,
  domain_id order_id_domain,
  CONSTRAINT orders_natural_pkey PRIMARY KEY (code)
);

CREATE TABLE order_notes (
  order_id uuid,
  author_email text,
  CONSTRAINT order_notes_pkey PRIMARY KEY (order_id, author_email)
);

CREATE TABLE locale_keys (
  id uuid,
  locale character varying(32),
  CONSTRAINT locale_keys_pkey PRIMARY KEY (id, locale)
);

CREATE TABLE domain_keys (
  id order_id_domain,
  CONSTRAINT domain_keys_pkey PRIMARY KEY (id)
);

CREATE TABLE order_flags (
  order_id uuid,
  flag order_flag_kinds,
  CONSTRAINT order_flags_pkey PRIMARY KEY (order_id, flag)
);

CREATE TABLE partitioned_orders (
  id uuid,
  code text,
  CONSTRAINT partitioned_orders_pkey PRIMARY KEY (id, code)
) PARTITION BY RANGE (id);

CREATE TABLE audit_log (
  message text
);

ALTER TABLE orders ADD CONSTRAINT orders_currency_code_fkey FOREIGN KEY (currency_code) REFERENCES currencies (code);
ALTER TABLE orders ADD CONSTRAINT orders_parent_fkey FOREIGN KEY (parent_id) REFERENCES currencies (id);
