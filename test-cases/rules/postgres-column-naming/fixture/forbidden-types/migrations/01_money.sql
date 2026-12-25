-- 2.1 Report: total_price is numeric.
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  total_price numeric,
  unit_price numeric(12, 2),
  tax_price decimal(10, 2),
  fee_price real,
  net_price float4,
  list_price double precision,
  gross_price float8,
  -- 2.3 Accept (clean twins): non-decimal types and array type numeric[].
  price_level smallint,
  price_minor_units bigint,
  price_note text,
  price_history numeric[],
  -- 2.4 Generated column: reported when skipGeneratedColumns is false, skipped when true.
  computed_price numeric GENERATED ALWAYS AS (price_minor_units / 100.0) STORED
);
