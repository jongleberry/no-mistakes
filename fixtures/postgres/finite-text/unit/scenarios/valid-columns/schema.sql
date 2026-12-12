CREATE TYPE invoice_states AS ENUM ('open', 'closed');

CREATE TABLE invoices (
  status invoice_states,
  invoice_status_id uuid
);

CREATE TABLE accounts (
  plan_code text,
  display_name text,
  score integer,
  display_status_label text,
  alternate_status_label text,
  kind_label text,
  reason_code text,
  label text
);

CREATE TABLE webhook_deliveries (
  event_type text
);

CREATE TABLE invoice_statuses (
  id uuid
);

CREATE TABLE plans (
  code text
);

ALTER TABLE plans ADD UNIQUE (code);
ALTER TABLE invoice_statuses ADD UNIQUE (id);
ALTER TABLE invoices ADD CONSTRAINT fk FOREIGN KEY (invoice_status_id) REFERENCES invoice_statuses (id);
ALTER TABLE accounts ADD CONSTRAINT fk FOREIGN KEY (plan_code) REFERENCES plans (code);

ALTER TABLE accounts ADD CONSTRAINT ck_code CHECK ((plan_code = 'free'::text));
ALTER TABLE accounts ADD CONSTRAINT ck_score CHECK ((score = ANY (ARRAY['-1'::integer, 0, 1])));
ALTER TABLE accounts ADD CONSTRAINT ck_status CHECK ((display_status_label <> ALL (ARRAY['deleted'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_mixed CHECK ((display_status_label = ANY (ARRAY[alternate_status_label, 'x'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_or CHECK (((kind_label <> 'refund'::text) OR (reason_code = 'fraud'::text)));
ALTER TABLE accounts ADD CONSTRAINT ck_len CHECK ((char_length(label) <= 100));
