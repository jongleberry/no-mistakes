CREATE TABLE invoices (
  -- no-mistakes-disable-next-line postgres-column-naming: legacy billing name
  due timestamptz,
  expires timestamptz
);
