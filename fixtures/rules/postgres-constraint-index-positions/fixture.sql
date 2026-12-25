DROP TABLE IF EXISTS batch_lines;
CREATE TABLE batch_lines (
  batch_id integer,
  line_no integer,
  UNIQUE (batch_id, line_no)
);
CREATE TABLE audit_entries (
  id uuid PRIMARY KEY,
  entry text
);
ALTER TABLE audit_entries ADD CONSTRAINT audit_entries_entry_key UNIQUE (entry);
CREATE TABLE shipment_items (
  shipment_id integer,
  item_id integer
);
ALTER TABLE shipment_items ADD CONSTRAINT shipment_items_pkey PRIMARY KEY (shipment_id, item_id);
