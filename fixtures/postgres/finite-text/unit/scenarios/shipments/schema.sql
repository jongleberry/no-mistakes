CREATE TABLE shipments (
  state text,
  lost_at timestamp with time zone
);

ALTER TABLE shipments ADD CONSTRAINT ck_extra CHECK (((state <> 'lost'::text) OR (lost_at IS NOT NULL)));
ALTER TABLE shipments ADD CONSTRAINT ck_values CHECK ((state = ANY (ARRAY['new'::text, 'sent'::text, 'lost'::text])));
