CREATE TABLE accounts (
  status text,
  peer_status text,
  foreign_status text,
  generated_status text GENERATED ALWAYS AS (NULL) STORED,
  bounded_state varchar(12),
  quoted_kind text
);

CREATE TABLE status_lookup (
  value text
);

ALTER TABLE status_lookup ADD UNIQUE (value);
ALTER TABLE accounts ADD CONSTRAINT fk_status FOREIGN KEY (foreign_status) REFERENCES status_lookup (value);

ALTER TABLE accounts ADD CONSTRAINT ck_status_domain CHECK ((status = ANY (ARRAY['draft'::text, 'sent'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_status_state CHECK ((status IN ('sent', 'paid')));
ALTER TABLE accounts ADD CONSTRAINT ck_status_unvalidated CHECK ((status = 'deleted'::text)) NOT VALID;
ALTER TABLE accounts ADD CONSTRAINT ck_peer CHECK ((peer_status = ANY (ARRAY['sent'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_foreign CHECK ((foreign_status = ANY (ARRAY['sent'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_generated CHECK ((generated_status = ANY (ARRAY['sent'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_bounded CHECK ((bounded_state::text = ANY (ARRAY['open'::text, 'closed'::text])));
ALTER TABLE accounts ADD CONSTRAINT ck_quoted CHECK ((quoted_kind = 'O''Reilly'::text));
