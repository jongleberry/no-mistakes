CREATE TABLE invoices (
  -- no-mistakes-disable-next-line postgres-finite-text-columns
  status text CHECK (status = 'open'),
  state text CHECK (state = 'paid')
);
