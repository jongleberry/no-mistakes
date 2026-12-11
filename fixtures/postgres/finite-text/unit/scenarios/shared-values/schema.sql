CREATE TABLE invoices (
  status text
);

CREATE TABLE bills (
  state text
);

CREATE TABLE quotes (
  status text
);

ALTER TABLE invoices ADD CONSTRAINT ck CHECK ((status = ANY (ARRAY['draft'::text, 'sent'::text, 'paid'::text])));
ALTER TABLE bills ADD CONSTRAINT ck CHECK ((state = ANY (ARRAY['paid'::text, 'draft'::text, 'sent'::text])));
ALTER TABLE quotes ADD CONSTRAINT ck CHECK ((status IN ('sent', 'paid', 'draft')));
