CREATE TABLE users (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid()
);

CREATE TABLE profiles (
  id uuid PRIMARY KEY
);

CREATE TABLE unrecognized_defaults (
  id uuid PRIMARY KEY DEFAULT custom_uuid()
);

CREATE TABLE user_profiles (
  id uuid PRIMARY KEY REFERENCES users (id)
);

CREATE TABLE ordered_items (
  id uuid PRIMARY KEY DEFAULT uuidv7()
);

CREATE TABLE catalog_items (
  id uuid PRIMARY KEY DEFAULT pg_catalog.uuidv7()
);

CREATE TABLE composite_items (
  tenant_id uuid NOT NULL,
  id uuid NOT NULL,
  PRIMARY KEY (tenant_id, id)
);

CREATE TABLE serial_items (
  id bigint PRIMARY KEY
);

CREATE TABLE external_accounts (
  id uuid PRIMARY KEY
);

CREATE TABLE mirror_alpha (
  id uuid PRIMARY KEY
);

CREATE TABLE mirror_beta (
  id uuid PRIMARY KEY
);
