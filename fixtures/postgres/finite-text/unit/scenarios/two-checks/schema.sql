CREATE TABLE invoices (
  status text
);

ALTER TABLE invoices ADD CONSTRAINT ck_narrow CHECK (((status = 'sent'::text) OR (status = 'paid'::text)));
ALTER TABLE invoices ADD CONSTRAINT ck_domain CHECK ((status = ANY (ARRAY['draft'::text, 'sent'::text, 'paid'::text])));
