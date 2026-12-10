CREATE TABLE invoices (
  status text,
  CONSTRAINT ck CHECK ((status = ANY (ARRAY['draft'::text, 'sent'::text, 'paid'::text])))
);
