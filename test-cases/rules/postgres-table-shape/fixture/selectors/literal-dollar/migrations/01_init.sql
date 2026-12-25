-- Without matchColumnPattern: price$usd is a literal column name.
CREATE TABLE ok_price_usd (
  id uuid PRIMARY KEY,
  price$usd bigint
);

CREATE TABLE bad_price_usd (
  id uuid PRIMARY KEY,
  price_usd bigint
);

-- Without matchColumnPattern: price$$code is a literal column name (not unescaped).
CREATE TABLE ok_price_double_dollar (
  id uuid PRIMARY KEY,
  price$$code text
);

CREATE TABLE bad_price_double_dollar (
  id uuid PRIMARY KEY,
  price$code text
);

-- With matchColumnPattern: $$ in requiredColumns.name escapes to a literal $.
CREATE TABLE ok_escaped_dollar (
  id uuid PRIMARY KEY,
  item_minor_units bigint,
  price$code text
);

CREATE TABLE bad_escaped_dollar (
  id uuid PRIMARY KEY,
  item_minor_units bigint,
  price$$code text
);
