CREATE TABLE invoices (
  status text CHECK (status = 'open'), -- no-mistakes-disable-line postgres-finite-text-columns
  state text CHECK (state = 'paid')
);
