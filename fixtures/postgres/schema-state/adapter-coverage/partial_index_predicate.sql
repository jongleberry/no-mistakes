CREATE TABLE accounts (
  email text,
  amount integer,
  quota integer,
  tenant_id integer,
  enabled boolean,
  visible boolean
);

CREATE UNIQUE INDEX accounts_active_email_key
  ON accounts (email)
  WHERE (((amount + 1)::bigint) > (quota + 2))
    AND (((tenant_id)) = ((7)))
    AND (((enabled)) OR ((visible)));
