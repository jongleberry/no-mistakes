CREATE TABLE invoices (
  due timestamptz, -- no-mistakes-disable-line postgres-column-naming: legacy billing name
  expires timestamptz
);
