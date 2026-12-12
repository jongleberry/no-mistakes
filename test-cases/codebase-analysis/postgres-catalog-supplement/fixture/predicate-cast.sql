CREATE TYPE invoice_state AS ENUM ('paid', 'open', 'void');
CREATE TABLE invoices (
    id bigint NOT NULL,
    state invoice_state NOT NULL
);
CREATE INDEX open_invoices_idx ON invoices (id) WHERE state <> 'paid';
