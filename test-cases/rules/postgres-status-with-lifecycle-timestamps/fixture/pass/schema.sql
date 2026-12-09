CREATE TYPE invoice_statuses AS ENUM ('sent', 'paid');

CREATE TABLE invoices (
  status invoice_statuses GENERATED ALWAYS AS (('sent'::invoice_statuses)) STORED NOT NULL,
  sent_at timestamp with time zone,
  paid_at timestamp with time zone
);
