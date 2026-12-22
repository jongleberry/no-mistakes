-- 3.1 Report: no currency column on the row.
CREATE TABLE bad_missing_currency (
  id uuid PRIMARY KEY,
  price_minor_units bigint
);

-- 3.2 Accept (clean twin 1): shared currency_code.
CREATE TABLE ok_shared_currency (
  id uuid PRIMARY KEY,
  price_minor_units bigint,
  currency_code text NOT NULL
);

-- 3.3 Accept (clean twin 2): prefixed price_currency_code.
CREATE TABLE ok_prefixed_currency (
  id uuid PRIMARY KEY,
  price_minor_units bigint,
  price_currency_code text NOT NULL
);

-- 3.4 Accept: no *_minor_units column.
CREATE TABLE ok_unrelated (
  id uuid PRIMARY KEY,
  label text NOT NULL
);

-- 3.5 Report: second *_minor_units column lacks its own or shared currency.
CREATE TABLE bad_second_column_missing (
  id uuid PRIMARY KEY,
  price_minor_units bigint,
  shipping_minor_units bigint,
  price_currency_code text NOT NULL
);

-- 3.6 Accept: multiple *_minor_units columns satisfied by shared currency_code.
CREATE TABLE ok_multiple_with_shared (
  id uuid PRIMARY KEY,
  price_minor_units bigint,
  shipping_minor_units bigint,
  currency_code text NOT NULL
);

-- 3.7 Wrong type for typed-names test (passes untyped, fails type: text NOT NULL).
CREATE TABLE bad_currency_type (
  id uuid PRIMARY KEY,
  price_minor_units bigint,
  price_currency_code integer
);
