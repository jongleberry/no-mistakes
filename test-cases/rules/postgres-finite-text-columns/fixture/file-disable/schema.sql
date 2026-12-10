-- no-mistakes-disable-file postgres-finite-text-columns
CREATE TABLE invoices (
  status text CHECK (status = 'open')
);
