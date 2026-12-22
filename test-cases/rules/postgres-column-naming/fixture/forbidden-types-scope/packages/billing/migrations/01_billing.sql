CREATE TABLE billing_charges (
  id uuid PRIMARY KEY,
  total_price numeric,
  legacy_price numeric
);

CREATE TABLE ignored_prices (
  id uuid PRIMARY KEY,
  total_price numeric
);
