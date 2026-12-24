CREATE SCHEMA other;

CREATE TABLE "Users" (id uuid UNIQUE, tenant_id uuid, UNIQUE (tenant_id, id));
CREATE TABLE other."Users" (id uuid UNIQUE);
CREATE TABLE users (id uuid UNIQUE);
CREATE TABLE accounts (id uuid UNIQUE);

CREATE TABLE direct_lines (
  user_id uuid REFERENCES "Users" (id)
);

CREATE TABLE schema_lines (
  user_id uuid REFERENCES other."Users" (id)
);

CREATE TABLE composite_lines (
  tenant_id uuid,
  user_id uuid,
  FOREIGN KEY (tenant_id, user_id) REFERENCES "Users" (tenant_id, id)
);

CREATE TABLE members (
  tenant_id uuid,
  user_id uuid REFERENCES "Users" (id),
  UNIQUE (tenant_id, user_id)
);

CREATE TABLE member_lines (
  tenant_id uuid,
  user_id uuid,
  FOREIGN KEY (tenant_id, user_id) REFERENCES members (tenant_id, user_id)
);

CREATE TABLE wrong_table_lines (
  bad_user_id uuid REFERENCES accounts (id)
);

CREATE TABLE lowercase_lines (
  user_id uuid REFERENCES users (id)
);
